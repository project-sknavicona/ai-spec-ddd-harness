package hook

import (
	"fmt"
	"path"
	"path/filepath"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/visual"
)

// Input は、Claude Code がフックに標準入力で渡す JSON のうち、判定に使う部分。
type Input struct {
	Event     string         `json:"hook_event_name"`
	ToolName  string         `json:"tool_name"`
	ToolInput map[string]any `json:"tool_input"`
	Cwd       string         `json:"cwd"`
	// StopHookActive は、作業の終了時のフックで戻した後の、2 回目の呼び出しか（Claude Code が渡す）。
	StopHookActive bool `json:"stop_hook_active"`
}

// Decision は判定。Deny が空なら許可。
type Decision struct {
	Deny string
}

// protected は、AI が書き換えてはならない場所（道具だけが書く記録）。
var protected = []string{"spec/examinations/", "spec/approvals/", signoff.AcceptancesPath, ".sdh/attest/"}

// humanOnly は、AI のセッションから実行してはならない sdh のコマンド。
var humanOnly = map[string]bool{"examine": true, "approve": true, "accept": true}

// PreToolUse は、ツールの実行前の判定。
func PreToolUse(root string, in Input, toolVersion string) Decision {
	switch in.ToolName {
	case "Write", "Edit", "MultiEdit", "NotebookEdit":
		p, _ := in.ToolInput["file_path"].(string)
		if p == "" {
			p, _ = in.ToolInput["notebook_path"].(string)
		}
		rel, ok := relPath(root, p)
		if !ok {
			return Decision{}
		}
		if d := protectedPath(rel); d.Deny != "" {
			return d
		}
		return stageGate(root, rel, toolVersion)
	case "Bash":
		cmd, _ := in.ToolInput["command"].(string)
		for _, c := range Split(cmd) {
			if len(c.Args) >= 2 && isSdh(c.Args[0]) && humanOnly[c.Args[1]] {
				return Decision{Deny: fmt.Sprintf("sdh %s は人の端末でしか実行できません。AI のセッションからは実行しないでください。人に、端末で実行するよう依頼してください", c.Args[1])}
			}
			for _, r := range c.Redirects {
				if rel, ok := relPath(root, r); ok {
					if d := protectedPath(rel); d.Deny != "" {
						return d
					}
				}
			}
		}
	}
	return Decision{}
}

func isSdh(a string) bool {
	b := path.Base(filepath.ToSlash(a))
	return b == "sdh" || b == "sdh.exe"
}

func relPath(root, p string) (string, bool) {
	if p == "" {
		return "", false
	}
	if !filepath.IsAbs(p) {
		p = filepath.Join(root, p)
	}
	rel, err := filepath.Rel(root, p)
	if err != nil || strings.HasPrefix(rel, "..") {
		return "", false
	}
	return filepath.ToSlash(rel), true
}

func protectedPath(rel string) Decision {
	for _, p := range protected {
		if rel == p || (strings.HasSuffix(p, "/") && strings.HasPrefix(rel, p)) {
			return Decision{Deny: fmt.Sprintf("%s は道具（sdh）だけが書く記録です。AI は書き換えません", rel)}
		}
	}
	return Decision{}
}

// stageGate は、前の工程の審査・承認が無いのに、次の工程の成果物を書くことを止める。
func stageGate(root, rel, toolVersion string) Decision {
	s, _, err := spec.Load(root)
	if err != nil {
		return Decision{}
	}
	need := ""
	switch {
	case strings.HasPrefix(rel, "spec/strategic/") || strings.HasPrefix(rel, "spec/flows/"):
		need = "field"
	case strings.HasPrefix(rel, "spec/contexts/") || rel == "spec/laws.yaml" || rel == "spec/polestars.yaml":
		need = "strategy"
	case strings.HasPrefix(rel, "spec/features/"):
		need = "model"
	case strings.HasPrefix(rel, "spec/") || strings.HasPrefix(rel, ".sdh/"):
		return Decision{}
	default:
		if s.Field == nil || s.Field.Value.Code == nil {
			return Decision{}
		}
		inField := false
		for _, inc := range s.Field.Value.Code.Include {
			if telescope.Match(inc, rel) {
				inField = true
			}
		}
		for _, ex := range s.Field.Value.Code.Exclude {
			if telescope.Match(ex, rel) {
				inField = false
			}
		}
		if !inField {
			return Decision{}
		}
		// 視野のコードは、承認の有効な機能仕様があるときだけ書く
		for _, f := range s.Features {
			if signoff.Evaluate(s, "feature:"+f.Value.ID, toolVersion).Status == signoff.Valid {
				return Decision{}
			}
		}
		return Decision{Deny: fmt.Sprintf("%s は視野のコードですが、承認の有効な機能仕様がありません。先に機能仕様の承認を受けてください（sdh status）", rel)}
	}
	st := signoff.Evaluate(s, need, toolVersion)
	if st.Status == signoff.Valid {
		return Decision{}
	}
	return Decision{Deny: fmt.Sprintf("%s を書く前に、%s の%sが要ります（今は%s）。sdh status で確かめてください", rel, need, signoff.KindText(st.Kind),
		map[string]string{signoff.Stale: "失効", signoff.Missing: "まだ"}[st.Status])}
}

// PostToolUse は、ツールの実行後の判定。AI の目視を書いた後に、形・出典・指紋の誤りを AI に返す。
func PostToolUse(root string, in Input) Decision {
	switch in.ToolName {
	case "Write", "Edit", "MultiEdit":
	default:
		return Decision{}
	}
	p, _ := in.ToolInput["file_path"].(string)
	rel, ok := relPath(root, p)
	if !ok || !strings.HasPrefix(rel, visual.Dir+"/") {
		return Decision{}
	}
	var bad []string
	for _, e := range visual.Load(root) {
		if e.File == rel && e.Status == visual.StatusInvalid {
			bad = append(bad, fmt.Sprintf("%d 行目：%s", e.Line, e.Reason))
		}
	}
	if len(bad) == 0 {
		return Decision{}
	}
	return Decision{Deny: rel + " の目視に誤りがあります。直してください：" + strings.Join(bad, "／")}
}
