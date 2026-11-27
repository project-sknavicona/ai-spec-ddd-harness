package hook

import (
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"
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
	w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n")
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
		{"視野の審査の前でも context-map にコンテキストの名前を登録できる", Input{ToolName: "Write", ToolInput: map[string]any{"file_path": "spec/strategic/context-map.yaml"}}, false},
		{"視野は書ける",Input{ToolName: "Write", ToolInput: map[string]any{"file_path": "spec/field.yaml"}}, false},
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

// Bash の書き込み：語の上から分かるもの（> ・tee・sed -i・cp など）は実行の前に、
// 分からないもの（python -c など）は実行の後に、承認の有効な機能仕様が無いのに書いた視野のコードを見つける。
func TestBashWrites(t *testing.T) {
	root := setup(t) // 機能仕様が無い（承認の有効な機能仕様が無い）
	os.MkdirAll(filepath.Join(root, "src"), 0o755)
	for _, c := range []struct {
		cmd  string
		deny bool
	}{
		{"cat > src/a.go <<EOF\npackage a\nEOF", true},
		{"tee src/a.go < /dev/null", true},
		{"sed -i 's/a/b/' src/a.go", true},
		{"sed -i.bak -e 's/a/b/' src/a.go", true},
		{"cp /tmp/x.go src/a.go", true},
		{"mv src/old.go /tmp/", true}, // 元の場所から消える
		{"rm -f src/a.go", true},
		{"sed 's/a/b/' src/a.go", false},       // -i が無ければ読むだけ
		{"cp src/a.go /tmp/a.go", false},       // 視野の外へ写すだけ
		{"echo x > /tmp/out.txt", false},       // 根の外
		{"grep -rn x src > notes.txt", false},  // 視野の外のファイル
		{"go test ./... 2>&1 | tail", false},
	} {
		d := PreToolUse(root, Input{ToolName: "Bash", ToolInput: map[string]any{"command": c.cmd}}, "0.1.0")
		if (d.Deny != "") != c.deny {
			t.Errorf("%q: deny=%q, want deny=%v", c.cmd, d.Deny, c.deny)
		}
	}

	// 実行の後：印の後に書き換わった視野のコードを見つける。印の前のものは見ない
	os.WriteFile(filepath.Join(root, "src/before.go"), []byte("package a\n"), 0o644)
	past := time.Now().Add(-time.Minute)
	os.Chtimes(filepath.Join(root, "src/before.go"), past, past)
	PreToolUse(root, Input{ToolName: "Bash", ToolInput: map[string]any{"command": `python3 -c "..."`}}, "0.1.0")
	time.Sleep(20 * time.Millisecond)
	os.WriteFile(filepath.Join(root, "src/by_python.go"), []byte("package a\n"), 0o644)
	d := PostToolUse(root, Input{ToolName: "Bash"}, "0.1.0")
	if !strings.Contains(d.Deny, "src/by_python.go") || strings.Contains(d.Deny, "src/before.go") {
		t.Errorf("実行の後の確かめが違います：%q", d.Deny)
	}
}

// 元に戻した（中身が最後のコミットと同じ）ファイルは、書き換えとして咎めない。
func TestBashWrittenRestored(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	root := setup(t)
	os.MkdirAll(filepath.Join(root, "src"), 0o755)
	os.WriteFile(filepath.Join(root, "src/a.go"), []byte("package a\n"), 0o644)
	for _, args := range [][]string{{"init", "-q"}, {"add", "."}, {"-c", "user.name=x", "-c", "user.email=x@x", "commit", "-qm", "x"}} {
		if out, err := exec.Command("git", append([]string{"-C", root}, args...)...).CombinedOutput(); err != nil {
			t.Fatalf("git %v: %v %s", args, err, out)
		}
	}
	PreToolUse(root, Input{ToolName: "Bash", ToolInput: map[string]any{"command": "git checkout -- src/a.go"}}, "0.1.0")
	time.Sleep(20 * time.Millisecond)
	os.WriteFile(filepath.Join(root, "src/a.go"), []byte("package a\n"), 0o644) // 同じ中身で書き直す
	if d := PostToolUse(root, Input{ToolName: "Bash"}, "0.1.0"); d.Deny != "" {
		t.Errorf("元に戻したのに咎めました：%q", d.Deny)
	}
}
