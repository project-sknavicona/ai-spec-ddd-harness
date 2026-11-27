// Package python は Python の望遠鏡。字句解析で、法則に要る観測事実だけを読む。
// 部品はファイル（モジュール）。import と from … import（相対の import を含む）を依存として読む。
package python

import (
	"path"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
)

type kind int

const (
	ident kind = iota
	str
	punct
	comment
	newline // 論理行の終わり（括弧の中の改行と、\ による継続は含まない）
	number
)

type token struct {
	kind kind
	text string
	line int
	col  int // 行の先頭からの位置（字下げの深さを見るため）
}

// lex は Python の字句解析を行う。文字列（接頭辞 r・b・f・u、三重引用符）とコメントを正しく飛ばす。
func lex(src string) []token {
	var out []token
	line, col, depth := 1, 0, 0
	i := 0
	emit := func(k kind, text string, l, c int) { out = append(out, token{k, text, l, c}) }
	for i < len(src) {
		c := src[i]
		switch {
		case c == '\n':
			if depth == 0 && len(out) > 0 && out[len(out)-1].kind != newline {
				emit(newline, "", line, col)
			}
			line++
			col = 0
			i++
			continue
		case c == '\\' && i+1 < len(src) && src[i+1] == '\n':
			line++
			col = 0
			i += 2
			continue
		case c == ' ' || c == '\t' || c == '\r' || c == '\f':
		case c == '#':
			start := i + 1
			for i < len(src) && src[i] != '\n' {
				i++
			}
			emit(comment, src[start:i], line, col)
			continue
		case isStrStart(src[i:]):
			l0, c0 := line, col
			for src[i] != '"' && src[i] != '\'' { // 接頭辞
				i++
				col++
			}
			q := src[i]
			triple := i+2 < len(src) && src[i+1] == q && src[i+2] == q
			var b strings.Builder
			if triple {
				i += 3
				end := strings.Index(src[i:], strings.Repeat(string(q), 3))
				if end < 0 {
					end = len(src) - i
				}
				b.WriteString(src[i : i+end])
				line += strings.Count(src[i:i+end], "\n")
				i += end + 3
			} else {
				i++
				for i < len(src) && src[i] != q && src[i] != '\n' {
					if src[i] == '\\' && i+1 < len(src) {
						b.WriteByte(src[i+1])
						i += 2
						continue
					}
					b.WriteByte(src[i])
					i++
				}
				if i < len(src) && src[i] == q {
					i++
				}
			}
			emit(str, b.String(), l0, c0)
			continue
		case isIdentStart(src[i:]):
			start := i
			for i < len(src) && isIdentPart(src[i:]) {
				_, size := utf8.DecodeRuneInString(src[i:])
				i += size
			}
			emit(ident, src[start:i], line, col)
			col += i - start
			continue
		case c >= '0' && c <= '9':
			start := i
			for i < len(src) && (isIdentPart(src[i:]) || src[i] == '.') {
				i++
			}
			emit(number, src[start:i], line, col)
			col += i - start
			continue
		default:
			if c == '(' || c == '[' || c == '{' {
				depth++
			} else if (c == ')' || c == ']' || c == '}') && depth > 0 {
				depth--
			}
			emit(punct, string(c), line, col)
		}
		i++
		col++
	}
	return out
}

func isStrStart(s string) bool {
	j := 0
	for j < len(s) && j < 3 && strings.ContainsRune("rRbBuUfF", rune(s[j])) {
		j++
	}
	return j < len(s) && (s[j] == '"' || s[j] == '\'')
}

func isIdentStart(s string) bool {
	r, _ := utf8.DecodeRuneInString(s)
	return r == '_' || unicode.IsLetter(r)
}

func isIdentPart(s string) bool {
	r, _ := utf8.DecodeRuneInString(s)
	return r == '_' || unicode.IsLetter(r) || unicode.IsDigit(r)
}

// Observe は、視野の Python のファイルを読む。
func Observe(sc *telescope.Scope, rd spec.Reader, toolVersion string) ([]fact.Fact, []telescope.Unread) {
	e := telescope.NewEmitter(sc, "python", toolVersion)
	exists := map[string]bool{}
	var roots []string // モジュールの探索の起点：根と、include のパターンの最初のフォルダー
	roots = append(roots, "")
	for _, f := range sc.Files {
		exists[f] = true
	}
	for _, f := range sc.Files {
		if i := strings.Index(f, "/"); i > 0 {
			r := f[:i]
			if !contains(roots, r) {
				roots = append(roots, r)
			}
		}
	}
	for _, f := range e.Files(".py") {
		src, digest, ok := e.Read(f, rd.Encoding)
		if !ok {
			continue
		}
		toks := lex(src)
		place, mapped := sc.PlaceOf(f)
		test := isTestFile(f)
		if !mapped {
			if test {
				tests(e, f, digest, toks)
			} else {
				e.Mapped(f)
			}
			continue
		}
		if !e.Unit(f, place, strings.TrimSuffix(path.Base(f), ".py"), e.Ev(f, 1, digest)) {
			continue
		}
		if test {
			tests(e, f, digest, toks)
			continue
		}
		code := withoutComments(toks)
		for i := 0; i < len(code); i++ {
			t := code[i]
			if t.kind != ident {
				continue
			}
			startOfLine := i == 0 || code[i-1].kind == newline || (code[i-1].kind == punct && code[i-1].text == ":")
			switch {
			case t.text == "class" && startOfLine && i+1 < len(code) && code[i+1].kind == ident:
				e.Type(f, code[i+1].text, place, e.Ev(f, code[i+1].line, digest))
			case t.text == "import" && startOfLine:
				for j := i + 1; j < len(code) && code[j].kind != newline; {
					name, k := dotted(code, j)
					if name != "" {
						addRel(e, f, digest, resolve(exists, roots, f, name, ""), t.line)
					}
					for k < len(code) && code[k].kind != newline && code[k].text != "," {
						k++ // as 別名
					}
					if k < len(code) && code[k].text == "," {
						k++
					}
					j = k
				}
			case t.text == "from" && startOfLine:
				// from .a.b import c, d
				j := i + 1
				dots := 0
				for j < len(code) && code[j].text == "." {
					dots++
					j++
				}
				// from . import x のように、. の直後が import なら、モジュールの名前は無い（import を名前として読まない）
				mod, k := "", j
				if j < len(code) && code[j].text != "import" {
					mod, k = dotted(code, j)
				}
				if k >= len(code) || code[k].text != "import" {
					continue
				}
				prefix := strings.Repeat(".", dots)
				var names []string
				for k++; k < len(code) && code[k].kind != newline; k++ {
					if code[k].kind == ident && code[k].text != "as" && (code[k-1].text == "import" || code[k-1].text == "," || code[k-1].text == "(") {
						names = append(names, code[k].text)
					}
				}
				resolved := false
				for _, n := range names {
					// from pkg import name の name は、サブモジュールのこともある
					if target := resolve(exists, roots, f, prefix+join(mod, n), ""); target != "" {
						addRel(e, f, digest, target, t.line)
						resolved = true
					}
				}
				if !resolved {
					addRel(e, f, digest, resolve(exists, roots, f, prefix+mod, ""), t.line)
				}
			case (t.text == "import_module" || t.text == "__import__") && i+2 < len(code) && code[i+1].text == "(":
				if code[i+2].kind == str && i+3 < len(code) && code[i+3].text == ")" {
					addRel(e, f, digest, resolve(exists, roots, f, code[i+2].text, ""), t.line)
				} else {
					e.Unread(f+":"+strconv.Itoa(t.line)+" の "+t.text, "読み込む先が変数で、ソースから決まらない")
				}
			}
		}
	}
	return e.Finish()
}

func addRel(e *telescope.Emitter, f, digest, target string, line int) {
	if target != "" {
		e.Rel(f, target, e.Ev(f, line, digest), nil)
	}
}

func join(a, b string) string {
	if a == "" {
		return b
	}
	return a + "." + b
}

// dotted は、a.b.c の形の名前を読む。
func dotted(code []token, i int) (string, int) {
	var parts []string
	for i < len(code) && code[i].kind == ident {
		parts = append(parts, code[i].text)
		if i+2 < len(code) && code[i+1].text == "." && code[i+2].kind == ident {
			i += 2
			continue
		}
		i++
		break
	}
	return strings.Join(parts, "."), i
}

// resolve は、モジュールの名前（先頭の . は相対）をリポジトリの中のファイルにする。見つからなければ ""（外のパッケージ）。
func resolve(exists map[string]bool, roots []string, from, name, _ string) string {
	dots := 0
	for dots < len(name) && name[dots] == '.' {
		dots++
	}
	rest := strings.ReplaceAll(name[dots:], ".", "/")
	var bases []string
	if dots > 0 {
		base := path.Dir(from)
		for k := 1; k < dots; k++ {
			base = path.Dir(base)
		}
		bases = []string{base}
	} else {
		bases = roots
	}
	for _, b := range bases {
		p := path.Join(b, rest)
		if rest == "" {
			p = b
		}
		for _, c := range []string{p + ".py", p + "/__init__.py"} {
			if exists[c] {
				return c
			}
		}
	}
	return ""
}

func withoutComments(ts []token) []token {
	out := make([]token, 0, len(ts))
	for _, t := range ts {
		if t.kind != comment {
			out = append(out, t)
		}
	}
	return out
}

func isTestFile(f string) bool {
	base := path.Base(f)
	return strings.HasPrefix(base, "test_") || strings.HasSuffix(base, "_test.py") || base == "tests.py"
}

// tests は、test で始まる関数と、受入基準の ID を読む。ID は、関数の名前、直前のコメント、docstring から集める。
func tests(e *telescope.Emitter, f, digest string, toks []token) {
	var comments []string
	for i := 0; i < len(toks); i++ {
		t := toks[i]
		switch {
		case t.kind == comment:
			comments = append(comments, t.text)
		case t.kind == ident && t.text == "def" && i+1 < len(toks) && toks[i+1].kind == ident && strings.HasPrefix(toks[i+1].text, "test"):
			name := toks[i+1].text
			texts := append([]string{}, comments...)
			// 関数の頭の : の後の最初の文字列が docstring
			for j := i + 2; j < len(toks); j++ {
				if toks[j].kind == punct && toks[j].text == ":" && (j+1 < len(toks)) {
					k := j + 1
					for k < len(toks) && (toks[k].kind == newline || toks[k].kind == comment) {
						k++
					}
					if k < len(toks) && toks[k].kind == str {
						texts = append(texts, toks[k].text)
					}
					break
				}
			}
			for _, id := range telescope.ACIDs(name, texts...) {
				e.Test(id, name, f, e.Ev(f, toks[i+1].line, digest))
			}
			comments = nil
		case t.kind == newline:
		case t.kind == punct && t.text == "@":
			// デコレーターは、コメントとの間にあってよい
		default:
			if t.kind != ident || i == 0 || toks[i-1].text != "@" {
				comments = nil
			}
		}
	}
}

func contains(xs []string, x string) bool {
	for _, s := range xs {
		if s == x {
			return true
		}
	}
	return false
}
