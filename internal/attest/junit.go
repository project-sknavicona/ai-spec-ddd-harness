package attest

import (
	"encoding/xml"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"time"
)

// JUnit の XML（Maven Surefire・Gradle・pytest --junitxml・jest-junit・vitest の junit 出力が共通で使う形）を読む。
// Go 以外の言語のテスト結果は、この形で受け取る。テストの名前は「クラス名#テスト名」で持つ。

type junitCase struct {
	Name      string    `xml:"name,attr"`
	Classname string    `xml:"classname,attr"`
	Failure   *struct{} `xml:"failure"`
	Error     *struct{} `xml:"error"`
	Skipped   *struct{} `xml:"skipped"`
}

type junitSuite struct {
	Cases  []junitCase  `xml:"testcase"`
	Suites []junitSuite `xml:"testsuite"`
}

// JUnitXML は、JUnit の XML の 1 ファイルから、テストごとの結果を読んで res に足す。
func JUnitXML(b []byte, res map[string]string) error {
	var root junitSuite
	// 根は <testsuites> か <testsuite>。どちらでも、中の testsuite と testcase をたどる。
	if err := xml.Unmarshal(b, &root); err != nil {
		return err
	}
	var walk func(s junitSuite)
	walk = func(s junitSuite) {
		for _, c := range s.Cases {
			st := "pass"
			switch {
			case c.Failure != nil || c.Error != nil:
				st = "fail"
			case c.Skipped != nil:
				st = "skip"
			}
			key := c.Classname + "#" + c.Name
			if res[key] != "fail" {
				res[key] = st
			}
		}
		for _, x := range s.Suites {
			walk(x)
		}
	}
	walk(root)
	return nil
}

// ReadJUnitFiles は、パターン（リポジトリの根からの相対。** は使えない。filepath.Glob の形）に合う JUnit の XML を読む。
// since より前に書かれたファイルは、前の実行の残りなので読まない（古い結果で受領証を作らないため）。
func ReadJUnitFiles(root string, patterns []string, since time.Time) (map[string]string, []string, error) {
	res := map[string]string{}
	var read []string
	for _, p := range patterns {
		ms, err := filepath.Glob(filepath.Join(root, filepath.FromSlash(p)))
		if err != nil {
			return nil, nil, fmt.Errorf("JUnit の XML の場所の書き方が誤っています（%s）: %v", p, err)
		}
		sort.Strings(ms)
		for _, m := range ms {
			st, err := os.Stat(m)
			if err != nil || st.IsDir() || st.ModTime().Before(since) {
				continue
			}
			b, err := os.ReadFile(m)
			if err != nil {
				return nil, nil, err
			}
			if err := JUnitXML(b, res); err != nil {
				return nil, nil, fmt.Errorf("JUnit の XML を読めません（%s）: %v", m, err)
			}
			rel, _ := filepath.Rel(root, m)
			read = append(read, filepath.ToSlash(rel))
		}
	}
	return res, read, nil
}

var reParams = regexp.MustCompile(`(\(.*\)|\[.*\])$`)

// baseName は、JUnit のテスト名から、引数の表示（JUnit 5 の "name()"・pytest の "name[case]"）を外す。
func baseName(n string) string {
	return strings.TrimSpace(reParams.ReplaceAllString(strings.TrimSpace(n), ""))
}

// matches は、テストの名前（tests の鍵）が、受入基準に結び付いたテスト ref に当たるか。
//   - Go：名前がそのまま一致する
//   - JUnit：「クラス名#テスト名」のテスト名（引数の表示を外したもの）が一致するか、
//     テスト名が、describe の名前などを前に付けた形（"<describe> <title>"・"<describe> > <title>"）で終わる
func matches(key string, ref TestRef) bool {
	if key == ref.Test {
		return true
	}
	i := strings.LastIndex(key, "#")
	if i < 0 {
		return false
	}
	name := baseName(key[i+1:])
	t := strings.TrimSpace(ref.Test)
	return name == t || strings.HasSuffix(name, " "+t) || strings.HasSuffix(name, ">"+t)
}

// classOf は、JUnit の鍵のクラス名の部分。
func classOf(key string) string {
	if i := strings.LastIndex(key, "#"); i >= 0 {
		return key[:i]
	}
	return ""
}

// lookup は、ref に当たるテストの結果を集める。同じ名前のテストが複数のクラスにあるときは、
// ref のファイル名（拡張子を除く）をクラス名に含むものに絞る（Java の OrderTest.java → com.shop.OrderTest など）。
func lookup(tests map[string]string, ref TestRef) []string {
	var hit []string
	for k := range tests {
		if matches(k, ref) {
			hit = append(hit, k)
		}
	}
	if len(hit) > 1 && ref.File != "" {
		stem := strings.TrimSuffix(path.Base(ref.File), path.Ext(ref.File))
		stem = strings.TrimSuffix(stem, ".test") // payment.test.ts
		stem = strings.TrimSuffix(stem, ".spec")
		var narrowed []string
		for _, k := range hit {
			if c := classOf(k); c != "" && strings.Contains(c, stem) {
				narrowed = append(narrowed, k)
			}
		}
		if len(narrowed) > 0 {
			hit = narrowed
		}
	}
	out := make([]string, 0, len(hit))
	for _, k := range hit {
		out = append(out, tests[k])
	}
	return out
}
