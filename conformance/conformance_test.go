// 適合テスト：testdata/cases/<例>/input を検査した結果が、testdata/cases/<例>/expected.json と一致するかを確かめる（04 の「適合テスト」）。
// 判定を変えたときは、go test ./conformance -update で期待する結果を書き直し、差分を人が確かめる。
package conformance

import (
	"bytes"
	"flag"
	"os"
	"path/filepath"
	"testing"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/check"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
)

// toolVersion は、適合テストで使う道具の版。版が上がっても期待する結果が変わらないように固定する。
const toolVersion = "0.1.0"

var update = flag.Bool("update", false, "期待する結果を書き直す")

func TestCases(t *testing.T) {
	dirs, err := filepath.Glob("testdata/cases/*")
	if err != nil || len(dirs) == 0 {
		t.Fatalf("例がありません: %v", err)
	}
	for _, dir := range dirs {
		t.Run(filepath.Base(dir), func(t *testing.T) {
			r, err := check.Run(filepath.Join(dir, "input"), toolVersion)
			if err != nil {
				t.Fatal(err)
			}
			var got bytes.Buffer
			if err := report.WriteJSON(&got, r); err != nil {
				t.Fatal(err)
			}
			want := filepath.Join(dir, "expected.json")
			if *update {
				if err := os.WriteFile(want, got.Bytes(), 0o644); err != nil {
					t.Fatal(err)
				}
				return
			}
			b, err := os.ReadFile(want)
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(bytes.ReplaceAll(b, []byte("\r\n"), []byte("\n")), got.Bytes()) {
				t.Errorf("結果が期待と違います\n--- 期待\n%s\n--- 結果\n%s", b, got.Bytes())
			}
		})
	}
}

// TestDeterministic は、同じ入力なら同じ結果になることを確かめる（01 の P4）。
func TestDeterministic(t *testing.T) {
	dirs, _ := filepath.Glob("testdata/cases/*")
	for _, dir := range dirs {
		var first []byte
		for i := 0; i < 5; i++ {
			r, err := check.Run(filepath.Join(dir, "input"), toolVersion)
			if err != nil {
				t.Fatal(err)
			}
			var b bytes.Buffer
			_ = report.WriteJSON(&b, r)
			if i == 0 {
				first = b.Bytes()
			} else if !bytes.Equal(first, b.Bytes()) {
				t.Fatalf("%s: 実行ごとに結果が変わります", dir)
			}
		}
	}
}
