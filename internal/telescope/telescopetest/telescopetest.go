// Package telescopetest は、言語ごとの読み取り（望遠鏡）の単体テストの共通部分。
// 小さなソースを一時フォルダーに書き、読み取りの結果を、比べやすい 1 行ずつの文字列にする。
package telescopetest

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
)

// Write は、files（根からの相対パス → 中身）を一時フォルダーに書き、根を返す。
func Write(t *testing.T, files map[string]string) string {
	t.Helper()
	root := t.TempDir()
	for p, s := range files {
		abs := filepath.Join(root, filepath.FromSlash(p))
		if err := os.MkdirAll(filepath.Dir(abs), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(abs, []byte(s), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	return root
}

// Scope は、include と、コードの場所とコンテキスト・層の対応（"パターン=コンテキスト/層"）から視野を作る。
func Scope(root string, include []string, places ...string) *telescope.Scope {
	code := &spec.FieldCode{Include: include}
	for _, p := range places {
		m, cl, _ := strings.Cut(p, "=")
		c, l, _ := strings.Cut(cl, "/")
		code.Contexts = append(code.Contexts, spec.CodeContext{Match: m, Context: c, Layer: l})
	}
	return telescope.NewScope(root, code)
}

// Lines は、観測事実を「述語 主語 鍵=値 …」の 1 行ずつにして並べる（値は、鍵の名前の順）。
func Lines(facts []fact.Fact) []string {
	var out []string
	for _, f := range facts {
		var kv []string
		if m, ok := f.Content.Value.(map[string]any); ok {
			for k, v := range m {
				kv = append(kv, fmt.Sprintf("%s=%v", k, v))
			}
			sort.Strings(kv)
		}
		out = append(out, strings.TrimSpace(f.Predicate+" "+f.Subject+" "+strings.Join(kv, " ")))
	}
	sort.Strings(out)
	return out
}

// Has は、lines の中に、want の語をすべて含む行があるかを確かめる。
func Has(t *testing.T, lines []string, want ...string) {
	t.Helper()
	for _, l := range lines {
		ok := true
		for _, w := range want {
			if !strings.Contains(" "+l+" ", " "+w+" ") {
				ok = false
				break
			}
		}
		if ok {
			return
		}
	}
	t.Errorf("%q をすべて含む行がありません:\n%s", want, strings.Join(lines, "\n"))
}

// None は、lines の中に、want の語をすべて含む行が無いことを確かめる。
func None(t *testing.T, lines []string, want ...string) {
	t.Helper()
	for _, l := range lines {
		ok := true
		for _, w := range want {
			if !strings.Contains(" "+l+" ", " "+w+" ") {
				ok = false
				break
			}
		}
		if ok {
			t.Errorf("%q をすべて含む行があります：%s", want, l)
		}
	}
}

// Unread は、未観測を「何：理由」の 1 行ずつにする。
func Unread(us []telescope.Unread) []string {
	var out []string
	for _, u := range us {
		out = append(out, u.What+"："+u.Reason)
	}
	sort.Strings(out)
	return out
}
