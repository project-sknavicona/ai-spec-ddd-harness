// Package clex は、C に似た書き方の言語（Java・TypeScript）の字句解析。
// コメント・文字列・テンプレート文字列を正しく飛ばしたうえで、語と記号の列にする。
// 正規表現で文字列を探すだけだと、コメントや文字列の中の import まで拾ってしまうため。
package clex

import (
	"strings"
	"unicode"
	"unicode/utf8"
)

// Kind は語の種類。
type Kind int

const (
	Ident Kind = iota
	String
	Number
	Punct
	Comment
	Template // テンプレート文字列（TypeScript の `…`）。中の ${…} は Inner に入る
)

// Token は 1 つの語。
type Token struct {
	Kind  Kind
	Text  string // String は引用符を除いた中身、Comment はコメントの中身
	Line  int
	Inner []Token // Template の ${…} の中の語
}

// Options は言語ごとの違い。
type Options struct {
	TextBlocks bool // Java の """…"""
	Templates  bool // TypeScript の `…`
	Regex      bool // TypeScript の正規表現の書き方（/…/）
}

// Lex は字句解析を行う。閉じていない文字列やコメントは、ファイルの終わりまでとする。
func Lex(src string, opt Options) []Token {
	l := &lexer{src: src, line: 1, opt: opt}
	return l.run(false)
}

type lexer struct {
	src  string
	pos  int
	line int
	opt  Options
}

func (l *lexer) peek(n int) byte {
	if l.pos+n < len(l.src) {
		return l.src[l.pos+n]
	}
	return 0
}

func (l *lexer) advance(n int) {
	for i := 0; i < n && l.pos < len(l.src); i++ {
		if l.src[l.pos] == '\n' {
			l.line++
		}
		l.pos++
	}
}

// run は語の列を作る。inTemplate なら、対応する } で止まる（テンプレート文字列の ${…} の中）。
func (l *lexer) run(inTemplate bool) []Token {
	var out []Token
	depth := 0
	for l.pos < len(l.src) {
		c := l.src[l.pos]
		switch {
		case c == '\n' || c == ' ' || c == '\t' || c == '\r' || c == '\f':
			l.advance(1)
		case c == '/' && l.peek(1) == '/':
			start, line := l.pos+2, l.line
			for l.pos < len(l.src) && l.src[l.pos] != '\n' {
				l.pos++
			}
			out = append(out, Token{Kind: Comment, Text: l.src[start:l.pos], Line: line})
		case c == '/' && l.peek(1) == '*':
			start, line := l.pos+2, l.line
			end := strings.Index(l.src[start:], "*/")
			if end < 0 {
				end = len(l.src) - start
			}
			text := l.src[start : start+end]
			l.advance(2 + end + 2)
			out = append(out, Token{Kind: Comment, Text: text, Line: line})
		case l.opt.TextBlocks && c == '"' && l.peek(1) == '"' && l.peek(2) == '"':
			start, line := l.pos+3, l.line
			end := strings.Index(l.src[start:], `"""`)
			if end < 0 {
				end = len(l.src) - start
			}
			text := l.src[start : start+end]
			l.advance(3 + end + 3)
			out = append(out, Token{Kind: String, Text: text, Line: line})
		case c == '"' || c == '\'':
			out = append(out, l.quoted(c))
		case l.opt.Templates && c == '`':
			out = append(out, l.template())
		case l.opt.Regex && c == '/' && regexAllowed(out):
			out = append(out, l.regex())
		case inTemplate && c == '{':
			depth++
			out = append(out, Token{Kind: Punct, Text: "{", Line: l.line})
			l.advance(1)
		case inTemplate && c == '}':
			if depth == 0 {
				l.advance(1)
				return out
			}
			depth--
			out = append(out, Token{Kind: Punct, Text: "}", Line: l.line})
			l.advance(1)
		case isIdentStart(l.src[l.pos:]):
			start, line := l.pos, l.line
			for l.pos < len(l.src) && isIdentPart(l.src[l.pos:]) {
				_, size := utf8.DecodeRuneInString(l.src[l.pos:])
				l.pos += size
			}
			out = append(out, Token{Kind: Ident, Text: l.src[start:l.pos], Line: line})
		case c >= '0' && c <= '9':
			start, line := l.pos, l.line
			for l.pos < len(l.src) && (isIdentPart(l.src[l.pos:]) || l.src[l.pos] == '.') {
				l.pos++
			}
			out = append(out, Token{Kind: Number, Text: l.src[start:l.pos], Line: line})
		default:
			out = append(out, Token{Kind: Punct, Text: string(c), Line: l.line})
			l.advance(1)
		}
	}
	return out
}

func (l *lexer) quoted(q byte) Token {
	line := l.line
	l.advance(1)
	var b strings.Builder
	for l.pos < len(l.src) {
		c := l.src[l.pos]
		if c == '\\' && l.pos+1 < len(l.src) {
			b.WriteByte(l.src[l.pos+1])
			l.advance(2)
			continue
		}
		if c == q {
			l.advance(1)
			break
		}
		if c == '\n' { // 閉じていない文字列は行の終わりまで
			break
		}
		b.WriteByte(c)
		l.advance(1)
	}
	return Token{Kind: String, Text: b.String(), Line: line}
}

func (l *lexer) template() Token {
	t := Token{Kind: Template, Line: l.line}
	l.advance(1)
	var b strings.Builder
	for l.pos < len(l.src) {
		c := l.src[l.pos]
		if c == '\\' && l.pos+1 < len(l.src) {
			b.WriteByte(l.src[l.pos+1])
			l.advance(2)
			continue
		}
		if c == '`' {
			l.advance(1)
			break
		}
		if c == '$' && l.peek(1) == '{' {
			l.advance(2)
			t.Inner = append(t.Inner, l.run(true)...)
			continue
		}
		b.WriteByte(c)
		l.advance(1)
	}
	t.Text = b.String()
	return t
}

func (l *lexer) regex() Token {
	line := l.line
	l.advance(1)
	inClass := false
	for l.pos < len(l.src) {
		c := l.src[l.pos]
		if c == '\\' {
			l.advance(2)
			continue
		}
		if c == '\n' {
			break
		}
		if c == '[' {
			inClass = true
		} else if c == ']' {
			inClass = false
		} else if c == '/' && !inClass {
			l.advance(1)
			for l.pos < len(l.src) && isIdentPart(l.src[l.pos:]) { // フラグ
				l.pos++
			}
			break
		}
		l.advance(1)
	}
	return Token{Kind: Punct, Text: "/regex/", Line: line}
}

// regexAllowed は、直前の語から、/ が割り算ではなく正規表現の始まりかを決める。
func regexAllowed(prev []Token) bool {
	for i := len(prev) - 1; i >= 0; i-- {
		t := prev[i]
		if t.Kind == Comment {
			continue
		}
		switch t.Kind {
		case Ident:
			switch t.Text {
			case "return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "throw", "yield", "await":
				return true
			}
			return false
		case Number, String, Template:
			return false
		case Punct:
			return t.Text != ")" && t.Text != "]" && t.Text != "}"
		}
	}
	return true
}

func isIdentStart(s string) bool {
	r, _ := utf8.DecodeRuneInString(s)
	return r == '_' || r == '$' || unicode.IsLetter(r)
}

func isIdentPart(s string) bool {
	r, _ := utf8.DecodeRuneInString(s)
	return r == '_' || r == '$' || unicode.IsLetter(r) || unicode.IsDigit(r)
}

// Code は、コメントを除いた語の列を返す。
func Code(ts []Token) []Token {
	out := make([]Token, 0, len(ts))
	for _, t := range ts {
		if t.Kind != Comment {
			out = append(out, t)
		}
	}
	return out
}
