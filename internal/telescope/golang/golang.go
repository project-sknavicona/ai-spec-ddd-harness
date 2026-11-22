// Package golang は Go の望遠鏡。標準ライブラリの構文解析（go/parser）で、法則に要る観測事実だけを読む。
package golang

import (
	"bufio"
	"bytes"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
)

// reAC は、受入基準の ID（コメントに書く形）。
var reAC = regexp.MustCompile(`\bAC-[0-9]{4,}-[0-9]{2,}\b`)

// reACName は、テスト関数の名前に書く形（Go の名前に - は使えないので _ で区切る。例：TestAC_0012_01_割引）。
var reACName = regexp.MustCompile(`AC_?([0-9]{4,})_([0-9]{2,})`)

// Observe は、視野の Go のファイルを読んで観測事実を作る。
func Observe(sc *telescope.Scope, toolVersion string) ([]fact.Fact, []telescope.Unread) {
	o := &observer{sc: sc, ver: "go-telescope@" + toolVersion, pkgPlace: map[string]telescope.Place{}}
	o.loadModule()
	var files []string
	for _, f := range sc.Files {
		if strings.HasSuffix(f, ".go") {
			files = append(files, f)
		}
	}
	unmapped := map[string]int{}
	for _, f := range files {
		_, mapped := sc.PlaceOf(f)
		switch {
		case mapped:
			o.file(f, true)
		case strings.HasSuffix(f, "_test.go"):
			// テストは、コンテキストに属さない場所（例：test/cobol/）に置いてもよい。受入基準との結び付きだけを読む。
			o.file(f, false)
		default:
			unmapped[path.Dir(f)]++
		}
	}
	dirs := make([]string, 0, len(unmapped))
	for d := range unmapped {
		dirs = append(dirs, d)
	}
	sort.Strings(dirs)
	for _, d := range dirs {
		o.unread = append(o.unread, telescope.Unread{
			What:   fmt.Sprintf("%s の Go のコード（%d ファイル）", d, unmapped[d]),
			Reason: "コンテキストの対応が無い（field.yaml の code.contexts）",
		})
	}
	o.resolveRelations()
	fact.Sort(o.facts)
	return o.facts, o.unread
}

type observer struct {
	sc       *telescope.Scope
	ver      string
	module   string // go.mod の module のパス
	facts    []fact.Fact
	unread   []telescope.Unread
	pkgPlace map[string]telescope.Place // パッケージのフォルダー → コンテキストと層
	imports  []pendingImport
}

type pendingImport struct {
	from, target, source, digest string
}

func (o *observer) loadModule() {
	b, err := os.ReadFile(filepath.Join(o.sc.Root, "go.mod"))
	if err != nil {
		return
	}
	sc := bufio.NewScanner(bytes.NewReader(b))
	for sc.Scan() {
		line := strings.TrimSpace(sc.Text())
		if strings.HasPrefix(line, "module ") {
			o.module = strings.Trim(strings.TrimSpace(strings.TrimPrefix(line, "module ")), `"`)
			return
		}
	}
}

func (o *observer) ev(file string, line int, digest string) fact.Evidence {
	return fact.Evidence{Origin: fact.OriginTelescope, Source: fmt.Sprintf("%s:%d", file, line), Digest: digest, Observer: o.ver}
}

func (o *observer) file(rel string, mapped bool) {
	b, err := os.ReadFile(filepath.Join(o.sc.Root, filepath.FromSlash(rel)))
	if err != nil {
		o.unread = append(o.unread, telescope.Unread{What: rel, Reason: "読めない"})
		return
	}
	fset := token.NewFileSet()
	f, err := parser.ParseFile(fset, rel, b, parser.ParseComments|parser.SkipObjectResolution)
	if err != nil {
		o.unread = append(o.unread, telescope.Unread{What: rel, Reason: "Go の構文として読めない"})
		return
	}
	digest := telescope.Digest(b)
	place, _ := o.sc.PlaceOf(rel)
	dir := path.Dir(rel)
	isTest := strings.HasSuffix(rel, "_test.go")

	if !mapped {
		o.tests(f, fset, rel, digest)
		return
	}
	if prev, ok := o.pkgPlace[dir]; !ok {
		o.pkgPlace[dir] = place
		o.facts = append(o.facts, fact.New("component", "code", dir, "is_package",
			map[string]any{"lang": "go", "name": f.Name.Name, "context": place.Context, "layer": place.Layer},
			o.ev(rel, fset.Position(f.Name.Pos()).Line, digest)))
	} else if prev != place {
		o.unread = append(o.unread, telescope.Unread{What: rel, Reason: fmt.Sprintf("同じパッケージ %s の中で、コンテキストか層の対応が違う", dir)})
		return
	}

	if !isTest {
		for _, imp := range f.Imports {
			p, _ := strconv.Unquote(imp.Path.Value)
			o.imports = append(o.imports, pendingImport{from: dir, target: p, source: fmt.Sprintf("%s:%d", rel, fset.Position(imp.Pos()).Line), digest: digest})
		}
		for _, d := range f.Decls {
			gd, ok := d.(*ast.GenDecl)
			if !ok || gd.Tok != token.TYPE {
				continue
			}
			for _, sp := range gd.Specs {
				ts := sp.(*ast.TypeSpec)
				o.facts = append(o.facts, fact.New("component", "code", dir+"."+ts.Name.Name, "declares_type",
					map[string]any{"name": ts.Name.Name, "context": place.Context, "layer": place.Layer},
					o.ev(rel, fset.Position(ts.Pos()).Line, digest)))
			}
		}
		return
	}
	o.tests(f, fset, rel, digest)
}

// tests は、テスト関数と、それが確かめる受入基準の ID を読む。
func (o *observer) tests(f *ast.File, fset *token.FileSet, rel, digest string) {
	for _, d := range f.Decls {
		fd, ok := d.(*ast.FuncDecl)
		if !ok || fd.Recv != nil || !strings.HasPrefix(fd.Name.Name, "Test") {
			continue
		}
		ids := map[string]bool{}
		if fd.Doc != nil {
			for _, id := range reAC.FindAllString(fd.Doc.Text(), -1) {
				ids[id] = true
			}
		}
		if m := reACName.FindStringSubmatch(fd.Name.Name); m != nil {
			ids["AC-"+m[1]+"-"+m[2]] = true
		}
		line := fset.Position(fd.Pos()).Line
		for id := range ids {
			o.facts = append(o.facts, fact.New("trace", "test", id, "tested_by",
				map[string]any{"test": fd.Name.Name, "file": rel, "lang": "go"},
				o.ev(rel, line, digest)))
		}
	}
}

// resolveRelations は、import をリポジトリの中のパッケージのフォルダーに直して、依存の観測事実を作る。
// 標準ライブラリや外のモジュールへの依存は、法則が使わないので観測事実にしない。
func (o *observer) resolveRelations() {
	if o.module == "" {
		if len(o.imports) > 0 {
			o.unread = append(o.unread, telescope.Unread{What: "Go の import の行き先", Reason: "go.mod が無く、リポジトリの中のパッケージを特定できない"})
		}
		return
	}
	seen := map[string]bool{}
	for _, im := range o.imports {
		if im.target != o.module && !strings.HasPrefix(im.target, o.module+"/") {
			continue
		}
		target := strings.TrimPrefix(strings.TrimPrefix(im.target, o.module), "/")
		if target == "" {
			target = "."
		}
		key := im.from + "→" + target
		if seen[key] {
			continue
		}
		seen[key] = true
		from := o.pkgPlace[im.from]
		to, known := o.pkgPlace[target]
		v := map[string]any{"target": target, "from_context": from.Context, "from_layer": from.Layer}
		if known {
			v["to_context"] = to.Context
			v["to_layer"] = to.Layer
		}
		file, line := splitSource(im.source)
		o.facts = append(o.facts, fact.New("relation", "dependency", im.from, "depends_on", v, o.ev(file, line, im.digest)))
	}
}

func splitSource(s string) (string, int) {
	i := strings.LastIndex(s, ":")
	n, _ := strconv.Atoi(s[i+1:])
	return s[:i], n
}
