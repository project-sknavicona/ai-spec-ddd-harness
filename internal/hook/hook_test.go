package hook

import (
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

func TestSplit(t *testing.T) {
	cases := []struct {
		in   string
		want [][]string
	}{
		{`sdh approve model`, [][]string{{"sdh", "approve", "model"}}},
		{`grep -v "sdh approve" log.txt`, [][]string{{"grep", "-v", "sdh approve", "log.txt"}}},
		{`go test ./... && ./bin/sdh examine field`, [][]string{{"go", "test", "./..."}, {"./bin/sdh", "examine", "field"}}},
		{`echo 'a;b' | sdh check`, [][]string{{"echo", "a;b"}, {"sdh", "check"}}},
		{`x=$(sdh accept --law A)`, [][]string{{"x="}, {"sdh", "accept", "--law", "A"}}},
	}
	for _, c := range cases {
		var got [][]string
		for _, cmd := range Split(c.in) {
			got = append(got, cmd.Args)
		}
		if !reflect.DeepEqual(got, c.want) {
			t.Errorf("Split(%q) = %q, want %q", c.in, got, c.want)
		}
	}
	if r := Split(`echo x > spec/approvals/model.yaml 2>/dev/null`); len(r) != 1 || !reflect.DeepEqual(r[0].Redirects, []string{"spec/approvals/model.yaml", "/dev/null"}) {
		t.Errorf("redirects = %+v", r)
	}
}

func setup(t *testing.T) string {
	root := t.TempDir()
	w := func(p, s string) {
		p = filepath.Join(root, p)
		os.MkdirAll(filepath.Dir(p), 0o755)
		os.WriteFile(p, []byte(s), 0o644)
	}
	w("spec/harness.yaml", "format: sdh/harness@1\n")
	w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\ncode:\n  include: [src/**]\n")
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a, status: draft }\n")
	return root
}

func TestPreToolUse(t *testing.T) {
	root := setup(t)
	cases := []struct {
		name string
		in   Input
		deny bool
	}{
		{"承認の記録を書く", Input{ToolName: "Write", ToolInput: map[string]any{"file_path": filepath.Join(root, "spec/approvals/model.yaml")}}, true},
		{"受領証を書く", Input{ToolName: "Edit", ToolInput: map[string]any{"file_path": ".sdh/attest/abc.json"}}, true},
		{"sdh approve を実行", Input{ToolName: "Bash", ToolInput: map[string]any{"command": "cd x && sdh approve model"}}, true},
		{"sdh approve を grep するだけ", Input{ToolName: "Bash", ToolInput: map[string]any{"command": `grep -rn "sdh approve" docs`}}, false},
		{"sdh check は許す", Input{ToolName: "Bash", ToolInput: map[string]any{"command": "sdh check --format json"}}, false},
		{"シェルで承認の記録に書く", Input{ToolName: "Bash", ToolInput: map[string]any{"command": "echo x >> spec/acceptances.yaml"}}, true},
		{"視野の審査が無いのに戦略設計を書く", Input{ToolName: "Write", ToolInput: map[string]any{"file_path": "spec/strategic/glossary.yaml"}}, true},
		{"視野は書ける", Input{ToolName: "Write", ToolInput: map[string]any{"file_path": "spec/field.yaml"}}, false},
		{"承認された機能仕様が無いのに視野のコードを書く", Input{ToolName: "Write", ToolInput: map[string]any{"file_path": "src/a/x.go"}}, true},
		{"視野の外のファイルは書ける", Input{ToolName: "Write", ToolInput: map[string]any{"file_path": "README.md"}}, false},
	}
	for _, c := range cases {
		d := PreToolUse(root, c.in, "0.1.0")
		if (d.Deny != "") != c.deny {
			t.Errorf("%s: deny=%q, want deny=%v", c.name, d.Deny, c.deny)
		}
	}
}
