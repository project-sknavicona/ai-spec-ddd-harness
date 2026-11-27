// Package attest は、テストの受領証を作る（04 の「テストの受領証」）。
// 受領証は、手元で実行したテストのコマンド・結果・対象のコミット・受入基準ごとの合否を .sdh/attest/<コミット>.json に残す。
package attest

import (
	"bufio"
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

// Dir は受領証の置き場所。
const Dir = ".sdh/attest"

// Receipt は受領証。
type Receipt struct {
	Format      string            `json:"format"`
	Commit      string            `json:"commit"`
	Dirty       bool              `json:"dirty"` // コミットしていない変更があった
	Command     []string          `json:"command"`
	ExitCode    int               `json:"exit_code"`
	At          string            `json:"at"`
	ToolVersion string            `json:"tool_version"`
	Reader      string            `json:"reader"`  // 結果を読んだ形（go-test-json・junit-xml。両方なら go-test-json+junit-xml）
	Results     map[string]string `json:"results"` // 受入基準の ID → pass / fail / not_run
	Tests       map[string]string `json:"tests"`   // テストの名前（JUnit は「クラス名#テスト名」）→ pass / fail / skip（CI の再実行で照合する）
	Reports     []string          `json:"reports,omitempty"` // 読んだ JUnit の XML
}

// TestRef は、受入基準に結び付いたテスト。
type TestRef struct {
	AC   string
	Test string // テスト関数の名前（TypeScript は it・test の題）
	File string // テストのファイル（同じ名前のテストが複数あるときの絞り込みに使う）
}

// GoTestJSON は、go test -json の出力から、テストの名前ごとの結果を読む。
// サブテスト（TestX/case）は親の結果に含まれるので、親の名前で見る。
func GoTestJSON(out []byte) map[string]string {
	res := map[string]string{}
	sc := bufio.NewScanner(bytes.NewReader(out))
	sc.Buffer(make([]byte, 1024*1024), 64*1024*1024)
	for sc.Scan() {
		var ev struct {
			Action string `json:"Action"`
			Test   string `json:"Test"`
		}
		if json.Unmarshal(sc.Bytes(), &ev) != nil || ev.Test == "" || strings.Contains(ev.Test, "/") {
			continue
		}
		switch ev.Action {
		case "pass", "fail", "skip":
			if res[ev.Test] != "fail" {
				res[ev.Test] = ev.Action
			}
		}
	}
	return res
}

// Results は、テストの結果から受入基準ごとの合否を決める。結び付いたテストが 1 つでも落ちれば fail、
// 1 つも実行されていなければ not_run（skip だけのときも not_run）。
func Results(acs []string, refs []TestRef, tests map[string]string) map[string]string {
	by := map[string][]TestRef{}
	for _, r := range refs {
		by[r.AC] = append(by[r.AC], r)
	}
	out := map[string]string{}
	for _, ac := range acs {
		st := "not_run"
		var got []string
		for _, r := range by[ac] {
			got = append(got, lookup(tests, r)...)
		}
		for _, g := range got {
			switch g {
			case "fail":
				st = "fail"
			case "pass":
				if st != "fail" {
					st = "pass"
				}
			}
		}
		out[ac] = st
	}
	return out
}

// Save は受領証を書き、置き場所を返す。
func Save(root string, r *Receipt) (string, error) {
	name := r.Commit
	if name == "" {
		name = "no-commit"
	}
	rel := Dir + "/" + name + ".json"
	abs := filepath.Join(root, filepath.FromSlash(rel))
	if err := os.MkdirAll(filepath.Dir(abs), 0o755); err != nil {
		return "", err
	}
	b, err := json.MarshalIndent(r, "", "  ")
	if err != nil {
		return "", err
	}
	return rel, os.WriteFile(abs, append(b, '\n'), 0o644)
}

// SortedKeys は、受入基準の ID を並べて返す。
func SortedKeys(m map[string]string) []string {
	ks := make([]string, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Strings(ks)
	return ks
}
