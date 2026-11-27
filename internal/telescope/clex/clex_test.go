package clex

import (
	"strings"
	"testing"
)

func kinds(ts []Token, k Kind) []string {
	var out []string
	for _, t := range ts {
		if t.Kind == k {
			out = append(out, t.Text)
		}
	}
	return out
}

// 文字列・コメントの中の語を、コードの語として読まない（import や class を誤って拾わないため）。
func TestLexStringsAndComments(t *testing.T) {
	src := "import a; // import b\n/* class C */ String s = \"import \\\"d\\\"\"; char c = '\\'';\nclass E {}\n"
	ts := Lex(src, Options{})
	code := strings.Join(kinds(Code(ts), Ident), " ")
	if code != "import a String s char c class E" {
		t.Errorf("コードの語が違います：%q", code)
	}
	if got := kinds(ts, String); len(got) != 2 || got[0] != `import \"d\"` && got[0] != `import "d"` {
		t.Errorf("文字列が違います：%q", got)
	}
	if got := kinds(ts, Comment); len(got) != 2 {
		t.Errorf("コメントが違います：%q", got)
	}
	for _, x := range ts {
		if x.Kind == Ident && x.Text == "E" && x.Line != 3 {
			t.Errorf("行の数え方が違います：E は %d 行目", x.Line)
		}
	}
}

// Java のテキストブロック（"""…"""）の中は、複数行でも文字列。
func TestLexJavaTextBlock(t *testing.T) {
	src := "String q = \"\"\"\n  import x;\n  class Y\n  \"\"\";\nclass Z {}\n"
	ts := Lex(src, Options{TextBlocks: true})
	code := strings.Join(kinds(Code(ts), Ident), " ")
	if code != "String q class Z" {
		t.Errorf("テキストブロックの中を読んでいます：%q", code)
	}
}

// TypeScript のテンプレート文字列（`…${式}…`）と正規表現（/…/）。
func TestLexTypeScript(t *testing.T) {
	src := "const a = `import ${b} from x`;\nconst r = /import \\/c/g;\nconst d = e / f / g;\nimport h from 'i';\n"
	ts := Lex(src, Options{Templates: true, Regex: true})
	code := strings.Join(kinds(Code(ts), Ident), " ")
	if code != "const a const r const d e f g import h from" {
		t.Errorf("コードの語が違います：%q", code)
	}
	var inner []string
	for _, x := range ts {
		if x.Kind == Template {
			inner = append(inner, kinds(x.Inner, Ident)...)
		}
	}
	if strings.Join(inner, " ") != "b" {
		t.Errorf("テンプレートの ${} の中の語が違います：%q", inner)
	}
	if got := kinds(ts, String); len(got) != 1 || got[0] != "i" {
		t.Errorf("文字列が違います：%q", got)
	}
}

// 閉じていない文字列・コメントは、ファイルの終わりまでとする（止まらない）。
func TestLexUnclosed(t *testing.T) {
	for _, src := range []string{"a \"b", "a /* b", "a `b ${c"} {
		ts := Lex(src, Options{Templates: true})
		if len(ts) == 0 || ts[0].Text != "a" {
			t.Errorf("%q を読めません：%v", src, ts)
		}
	}
}
