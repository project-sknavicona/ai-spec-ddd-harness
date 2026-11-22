// Package java は Java の望遠鏡。字句解析で、法則に要る観測事実だけを読む。
// 部品はパッケージのフォルダー。import と、継承・実装（extends・implements）を依存として読む。
package java

import (
	"path"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/clex"
)

type parsed struct {
	file, digest, pkg string
	place             telescope.Place
	mapped            bool
	toks              []clex.Token
	imports           []imp
	types             []string
	supers            []imp // extends・implements に完全な名前（a.b.C）で書かれた型
}

type imp struct {
	name, member string // name は a.b.C か a.b（* のとき）
	wildcard     bool
	line         int
}

// Observe は、視野の Java のファイルを読む。
func Observe(sc *telescope.Scope, rd spec.Reader, toolVersion string) ([]fact.Fact, []telescope.Unread) {
	e := telescope.NewEmitter(sc, "java", toolVersion)
	var files []*parsed
	byFQCN := map[string]string{} // a.b.C → パッケージのフォルダー
	pkgDir := map[string]string{} // a.b → パッケージのフォルダー
	for _, f := range e.Files(".java") {
		src, digest, ok := e.Read(f, rd.Encoding)
		if !ok {
			continue
		}
		p := &parsed{file: f, digest: digest, toks: clex.Lex(src, clex.Options{TextBlocks: true})}
		p.place, p.mapped = sc.PlaceOf(f)
		scan(p)
		files = append(files, p)
		dir := path.Dir(f)
		if p.pkg != "" {
			if _, ok := pkgDir[p.pkg]; !ok {
				pkgDir[p.pkg] = dir
			}
			for _, t := range p.types {
				byFQCN[p.pkg+"."+t] = dir
			}
			byFQCN[p.pkg+"."+strings.TrimSuffix(path.Base(f), ".java")] = dir
		}
	}
	for _, p := range files {
		isTest := isTestFile(p.file)
		if !p.mapped {
			if isTest {
				tests(e, p)
			} else {
				e.Mapped(p.file)
			}
			continue
		}
		dir := path.Dir(p.file)
		if !e.Unit(dir, p.place, p.pkg, e.Ev(p.file, 1, p.digest)) {
			continue
		}
		if isTest {
			tests(e, p)
			continue
		}
		for _, t := range p.types {
			e.Type(dir, t, p.place, e.Ev(p.file, typeLine(p, t), p.digest))
		}
		for _, im := range p.imports {
			target := byFQCN[im.name]
			if im.wildcard {
				target = pkgDir[im.name]
			}
			if target != "" {
				e.Rel(dir, target, e.Ev(p.file, im.line, p.digest), nil)
			}
		}
		// 継承・実装：単純な名前で書いた型は、同じパッケージか import した型なので、上で依存になっている。
		// 完全な名前（a.b.C）で書いた型だけを、ここで依存にする。
		for _, sp := range p.supers {
			if target := byFQCN[sp.name]; target != "" {
				e.Rel(dir, target, e.Ev(p.file, sp.line, p.digest), nil)
			}
		}
		dynamic(e, p)
	}
	return e.Finish()
}

// scan は、package・import・型の宣言を読む。
func scan(p *parsed) {
	code := clex.Code(p.toks)
	for i := 0; i < len(code); i++ {
		t := code[i]
		if t.Kind != clex.Ident {
			continue
		}
		switch t.Text {
		case "package":
			if i == 0 || (i > 0 && code[i-1].Text != ".") {
				name, j := qualified(code, i+1)
				if name != "" && p.pkg == "" {
					p.pkg = name
				}
				i = j
			}
		case "import":
			if i > 0 && code[i-1].Text == "." {
				continue
			}
			j := i + 1
			static := j < len(code) && code[j].Text == "static"
			if static {
				j++
			}
			name, k := qualified(code, j)
			wild := false
			if k+1 < len(code) && code[k].Text == "." && code[k+1].Text == "*" {
				wild = true
				k += 2
			}
			if name != "" {
				if static && !wild && strings.Contains(name, ".") {
					name = name[:strings.LastIndex(name, ".")] // static import の最後はメンバーの名前
				}
				p.imports = append(p.imports, imp{name: name, wildcard: wild, line: t.Line})
			}
			i = k
		case "extends", "implements":
			for j := i + 1; j < len(code); {
				name, k := qualified(code, j)
				if name == "" {
					break
				}
				if strings.Contains(name, ".") {
					p.supers = append(p.supers, imp{name: name, line: code[j].Line})
				}
				if k < len(code) && code[k].Text == "<" { // 型引数は飛ばす
					for depth := 0; k < len(code); k++ {
						if code[k].Text == "<" {
							depth++
						} else if code[k].Text == ">" {
							depth--
							if depth == 0 {
								k++
								break
							}
						}
					}
				}
				if k < len(code) && code[k].Text == "," {
					j = k + 1
					continue
				}
				break
			}
		case "class", "interface", "enum", "record":
			if i > 0 && (code[i-1].Text == "." || code[i-1].Text == "@") {
				continue // Foo.class、@interface の注釈の宣言は下で扱う
			}
			if i+1 < len(code) && code[i+1].Kind == clex.Ident {
				p.types = append(p.types, code[i+1].Text)
			}
		}
	}
}

// qualified は、a.b.C の形の名前を読み、名前と次の位置を返す。
func qualified(code []clex.Token, i int) (string, int) {
	var parts []string
	for i < len(code) && code[i].Kind == clex.Ident {
		parts = append(parts, code[i].Text)
		if i+2 < len(code) && code[i+1].Text == "." && code[i+2].Kind == clex.Ident {
			i += 2
			continue
		}
		i++
		break
	}
	return strings.Join(parts, "."), i
}

func typeLine(p *parsed, name string) int {
	code := clex.Code(p.toks)
	for i := 1; i < len(code); i++ {
		if code[i].Text == name && code[i-1].Kind == clex.Ident {
			switch code[i-1].Text {
			case "class", "interface", "enum", "record":
				return code[i].Line
			}
		}
	}
	return 1
}

func isTestFile(f string) bool {
	base := path.Base(f)
	return strings.Contains(f, "/src/test/") || strings.HasPrefix(f, "src/test/") ||
		strings.HasSuffix(base, "Test.java") || strings.HasSuffix(base, "Tests.java") || strings.HasSuffix(base, "IT.java")
}

// tests は、@Test などの注釈を持つメソッドと、受入基準の ID を読む。
// ID は、メソッドの名前、注釈の文字列（@DisplayName など）、直前のコメントから集める。
func tests(e *telescope.Emitter, p *parsed) {
	var texts []string // 前の文の終わりからの、コメントと注釈の文字列
	testAnno := false
	for i := 0; i < len(p.toks); i++ {
		t := p.toks[i]
		switch {
		case t.Kind == clex.Comment:
			texts = append(texts, t.Text)
		case t.Kind == clex.Punct && (t.Text == ";" || t.Text == "{" || t.Text == "}"):
			texts, testAnno = nil, false
		case t.Kind == clex.Punct && t.Text == "@" && i+1 < len(p.toks):
			name := p.toks[i+1].Text
			if strings.HasSuffix(name, "Test") || name == "DisplayName" {
				if strings.HasSuffix(name, "Test") {
					testAnno = true
				}
			}
			// 注釈の引数の文字列を集める
			j := i + 2
			if j < len(p.toks) && p.toks[j].Text == "(" {
				for depth := 0; j < len(p.toks); j++ {
					if p.toks[j].Text == "(" {
						depth++
					} else if p.toks[j].Text == ")" {
						depth--
						if depth == 0 {
							break
						}
					} else if p.toks[j].Kind == clex.String {
						texts = append(texts, p.toks[j].Text)
					}
				}
				i = j
			} else {
				i++
			}
		case testAnno && t.Kind == clex.Ident && i+1 < len(p.toks) && p.toks[i+1].Text == "(":
			ids := telescope.ACIDs(t.Text, texts...)
			for _, id := range ids {
				e.Test(id, t.Text, p.file, e.Ev(p.file, t.Line, p.digest))
			}
			texts, testAnno = nil, false
		}
	}
}

// dynamic は、リフレクションや DI による結び付きを見つけ、未観測として出す。
func dynamic(e *telescope.Emitter, p *parsed) {
	code := clex.Code(p.toks)
	var found []string
	seen := map[string]bool{}
	for i := 0; i+2 < len(code); i++ {
		t := code[i]
		var what string
		switch {
		case t.Text == "Class" && code[i+1].Text == "." && code[i+2].Text == "forName":
			what = "Class.forName"
		case t.Text == "@" && (code[i+1].Text == "Autowired" || code[i+1].Text == "Inject" || code[i+1].Text == "Resource"):
			what = "@" + code[i+1].Text
		}
		if what != "" && !seen[what] {
			seen[what] = true
			found = append(found, what)
		}
	}
	if len(found) > 0 {
		sort.Strings(found)
		e.Unread(p.file+" の実行時の結び付き", "リフレクションや DI（"+strings.Join(found, "・")+"）で、つながる部品がソースから決まらない")
	}
}
