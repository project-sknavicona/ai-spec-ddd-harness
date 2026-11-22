package signoff

import (
	"fmt"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// Problem は、CI で見つかった、審査・承認の記録の問題。
type Problem struct {
	File    string
	Message string
}

// Git は、CI の確かめで使う git の操作（テストで差し替える）。
type Git func(args ...string) (string, error)

// CheckRecords は、範囲（base..head。base が空なら全履歴）で足されたか変えられた審査・承認の記録を確かめる（04 の「誰が審査・承認できるか」の 3）。
//   - 記録が、今の内容に対して有効か（失効した記録を足していないか）
//   - 記録をコミットした人が、記録の by（確かめた人）と同じか
//   - 承認の記録なら、まとまりのファイルを最後に変えたコミットの作者が、承認した人と違うか
//
// 人の同一性は、git のコミットの作者のメールアドレスで比べる。作者は書き換えられるので、
// 署名付きのコミットの必須化や、記録とワークフローのファイルの所有者レビュー（CODEOWNERS）と組み合わせる。
func CheckRecords(s *spec.Spec, git Git, base, head, toolVersion string) []Problem {
	var out []Problem
	rng := head
	if base != "" {
		rng = base + ".." + head
	}
	changed, err := git("log", "--format=", "--name-only", rng, "--", "spec/approvals", "spec/examinations")
	if err != nil {
		return []Problem{{Message: "git の履歴を読めません: " + err.Error()}}
	}
	seen := map[string]bool{}
	for _, f := range strings.Split(changed, "\n") {
		f = strings.TrimSpace(f)
		if f == "" || seen[f] || !strings.HasSuffix(f, ".yaml") {
			continue
		}
		seen[f] = true
		kind := KindApproval
		if strings.HasPrefix(f, "spec/examinations/") {
			kind = KindExamination
		}
		bundle := Stem(f)
		rec, err := Load(s.Root, kind, bundle)
		if err != nil {
			out = append(out, Problem{File: f, Message: err.Error()})
			continue
		}
		if rec == nil {
			continue // 範囲の中で消された記録
		}
		if rec.Kind != kind || rec.Bundle != bundle || rec.Format != Format {
			out = append(out, Problem{File: f, Message: "記録の形（format・kind・bundle）が、置き場所と合っていません。道具以外で書かれた疑いがあります"})
			continue
		}
		st := Evaluate(s, bundle, toolVersion)
		if st.Status != Valid {
			out = append(out, Problem{File: f, Message: fmt.Sprintf("%s の%sは有効ではありません（%s）", bundle, KindText(kind), st.Reason)})
		}
		line, err := git("log", "-1", "--format=%H %ae", head, "--", f)
		parts := strings.Fields(line)
		if err != nil || len(parts) != 2 {
			out = append(out, Problem{File: f, Message: "記録をコミットした人を、git の履歴から読めません"})
			continue
		}
		recCommit, committer := parts[0], parts[1]
		if !strings.EqualFold(committer, rec.By) {
			out = append(out, Problem{File: f, Message: fmt.Sprintf("記録の by（%s）と、記録をコミットした人（%s）が違います", rec.By, committer)})
		}
		if kind != KindApproval {
			continue
		}
		for _, fb := range rec.Files {
			if strings.Contains(fb.Path, "#") {
				continue
			}
			author, err := git("log", "-1", "--format=%ae", recCommit, "--", fb.Path)
			if err != nil {
				continue
			}
			if a := strings.TrimSpace(author); a != "" && strings.EqualFold(a, rec.By) {
				out = append(out, Problem{File: f, Message: fmt.Sprintf("%s を最後に書いた人（%s）が、%s を承認しています。承認は書いた人以外しかできません", fb.Path, a, bundle)})
			}
		}
	}
	return out
}
