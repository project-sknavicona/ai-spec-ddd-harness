// Package hook は、Claude Code のフックの判定を行う（05 の「フック」）。
// フックが止めるのは善意の AI のうっかりで、意図的な回避は CI とリポジトリの保護で止める。
package hook

import "strings"

// Command は、シェルの 1 つの単純なコマンド（語の列と、書き込みの行き先）。
type Command struct {
	Args      []string
	Redirects []string // > ・>> の行き先
}

// Split は、シェルのコマンドの文字列を、単純なコマンドの列に分ける。
// 引用符（' と "）・逆スラッシュ・区切り（; & | && || 改行）・括弧・書き込み（> >>）を扱う。
// 語が含まれるかどうか（部分一致）で判定すると、grep -v "sdh approve" のような読むだけのコマンドまで止めてしまうため、字句に分けてから判定する。
func Split(s string) []Command {
	var out []Command
	var cur Command
	var word strings.Builder
	inWord := false
	redirectNext := false
	flushWord := func() {
		if !inWord {
			return
		}
		w := word.String()
		if redirectNext {
			cur.Redirects = append(cur.Redirects, w)
			redirectNext = false
		} else {
			cur.Args = append(cur.Args, w)
		}
		word.Reset()
		inWord = false
	}
	flushCmd := func() {
		flushWord()
		if len(cur.Args) > 0 || len(cur.Redirects) > 0 {
			out = append(out, cur)
		}
		cur = Command{}
	}
	for i := 0; i < len(s); i++ {
		c := s[i]
		switch {
		case c == '\\' && i+1 < len(s):
			word.WriteByte(s[i+1])
			inWord = true
			i++
		case c == '\'':
			j := strings.IndexByte(s[i+1:], '\'')
			if j < 0 {
				j = len(s) - i - 1
			}
			word.WriteString(s[i+1 : i+1+j])
			inWord = true
			i += j + 1
		case c == '"':
			j := i + 1
			for j < len(s) && s[j] != '"' {
				if s[j] == '\\' && j+1 < len(s) {
					j++
				}
				word.WriteByte(s[j])
				j++
			}
			inWord = true
			i = j
		case c == ' ' || c == '\t':
			flushWord()
		case c == ';' || c == '\n' || c == '&' || c == '|' || c == '(' || c == ')' || c == '`':
			flushCmd()
		case c == '$' && i+1 < len(s) && s[i+1] == '(':
			flushCmd()
			i++
		case c == '>':
			flushWord()
			if i+1 < len(s) && s[i+1] == '>' {
				i++
			}
			if i+1 < len(s) && s[i+1] == '&' { // >&2 など
				i++
				continue
			}
			redirectNext = true
		case c == '<':
			flushWord()
		default:
			// 2> の 2 のような、書き込みの前の番号は語に含めない
			if c >= '0' && c <= '9' && !inWord && i+1 < len(s) && s[i+1] == '>' {
				continue
			}
			word.WriteByte(c)
			inWord = true
		}
	}
	flushCmd()
	return out
}
