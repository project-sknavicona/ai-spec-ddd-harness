// Package netcobol は、Linux 向けの NetCOBOL の望遠鏡。字句解析で、法則に要る観測事実だけを読む。
// 部品はプログラムのファイル。読むものは、PROGRAM-ID、定数で名前を書いた CALL、COPY（登録集）、
// 埋め込み SQL（EXEC SQL … END-EXEC）の表の名前と操作。
package netcobol

import (
	"bytes"
	"os"
	"path"
	"path/filepath"
	"strconv"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/encoding"
)

// Line は、注記と継続を処理した後の 1 行（元のファイルの行番号付き）。
type Line struct {
	N    int
	Text string
}

// Normalize は、ソースのバイト列を、コメントを除いた行の列にする。
// 固定形式（format: fixed）では、1〜6 桁目（一連番号）と 73 桁目以降を捨て、7 桁目（標識欄）を見る：
// * と / は注記行、D はデバッグ行（読まない）、- は継続行（前の行につなぐ）。
// 桁はバイトで数える（Shift_JIS の日本語は 1 文字 2 桁）ので、文字コードの変換は桁を切った後に行う。
// 自由形式（format: free）では、*> から行末までを注記とする（固定形式でも、*> の行内注記は除く）。
func Normalize(b []byte, enc, format string) ([]Line, error) {
	raw := bytes.Split(b, []byte("\n"))
	var out []Line
	for i, rl := range raw {
		rl = bytes.TrimRight(rl, "\r")
		n := i + 1
		var area []byte
		indicator := byte(' ')
		if format == "free" {
			area = rl
		} else {
			if len(rl) < 7 {
				continue
			}
			indicator = rl[6]
			end := len(rl)
			if end > 72 {
				end = 72
			}
			area = rl[7:end]
		}
		text, err := encoding.Decode(area, enc)
		if err != nil {
			return nil, err
		}
		switch indicator {
		case '*', '/', 'D', 'd':
			continue
		}
		text = stripInlineComment(text)
		if indicator == '-' && len(out) > 0 {
			cont := strings.TrimLeft(text, " ")
			prev := strings.TrimRight(out[len(out)-1].Text, " ")
			if strings.HasPrefix(cont, "'") || strings.HasPrefix(cont, `"`) {
				cont = cont[1:] // 継続した定数の、再開の引用符
			}
			out[len(out)-1].Text = prev + cont
			continue
		}
		out = append(out, Line{N: n, Text: text})
	}
	return out, nil
}

// stripInlineComment は、定数の外の *> から行末を除く。
func stripInlineComment(s string) string {
	var q byte
	for i := 0; i+1 < len(s); i++ {
		c := s[i]
		switch {
		case q != 0:
			if c == q {
				q = 0
			}
		case c == '\'' || c == '"':
			q = c
		case c == '*' && s[i+1] == '>':
			return s[:i]
		}
	}
	return s
}

// Token は語。Lit は定数（引用符で囲んだもの）か。
type Token struct {
	Text string
	Lit  bool
	Line int
}

// Tokenize は、行を語に分ける。区切りは空白・終止符（後ろが空白か行末のとき）・括弧・コンマ・セミコロン。
func Tokenize(lines []Line) []Token {
	var out []Token
	for _, l := range lines {
		s := l.Text
		for i := 0; i < len(s); {
			c := s[i]
			switch {
			case c == ' ' || c == '\t' || c == ',' || c == ';':
				i++
			case c == '\'' || c == '"':
				j := i + 1
				var b strings.Builder
				for j < len(s) {
					if s[j] == c {
						if j+1 < len(s) && s[j+1] == c { // 引用符の重ね書き
							b.WriteByte(c)
							j += 2
							continue
						}
						break
					}
					b.WriteByte(s[j])
					j++
				}
				out = append(out, Token{Text: b.String(), Lit: true, Line: l.N})
				i = j + 1
			case c == '.' && (i+1 == len(s) || s[i+1] == ' '):
				out = append(out, Token{Text: ".", Line: l.N})
				i++
			case c == '(' || c == ')':
				out = append(out, Token{Text: string(c), Line: l.N})
				i++
			default:
				j := i
				for j < len(s) && !strings.ContainsRune(" \t,;()'\"", rune(s[j])) && !(s[j] == '.' && (j+1 == len(s) || s[j+1] == ' ')) {
					j++
				}
				out = append(out, Token{Text: s[i:j], Line: l.N})
				i = j
			}
		}
	}
	return out
}

func is(t Token, kw string) bool { return !t.Lit && strings.EqualFold(t.Text, kw) }

type program struct {
	file, digest string
	place        telescope.Place
	mapped       bool
	names        []nameAt
	toks         []Token
}

type nameAt struct {
	name string
	line int
}

// Observe は、視野の NetCOBOL のファイルを読む。
func Observe(sc *telescope.Scope, rd spec.Reader, toolVersion string) ([]fact.Fact, []telescope.Unread) {
	e := telescope.NewEmitter(sc, "netcobol", toolVersion)
	format := rd.Format
	if format == "" {
		format = "fixed"
	}
	var progs []*program
	byName := map[string]string{} // PROGRAM-ID（大文字） → ファイル
	for _, f := range e.Files(".cbl", ".cob", ".cobol") {
		b, err := os.ReadFile(filepath.Join(sc.Root, filepath.FromSlash(f)))
		if err != nil {
			e.Unread(f, "読めない")
			continue
		}
		lines, err := Normalize(b, rd.Encoding, format)
		if err != nil {
			e.Unread(f, "文字コードを読めない（"+err.Error()+"）")
			continue
		}
		p := &program{file: f, digest: telescope.Digest(b), toks: Tokenize(lines)}
		p.place, p.mapped = sc.PlaceOf(f)
		for i := 0; i+2 < len(p.toks); i++ {
			if is(p.toks[i], "PROGRAM-ID") && p.toks[i+1].Text == "." {
				p.names = append(p.names, nameAt{name: p.toks[i+2].Text, line: p.toks[i+2].Line})
				byName[strings.ToUpper(p.toks[i+2].Text)] = f
			}
		}
		progs = append(progs, p)
	}
	for _, p := range progs {
		if !p.mapped {
			e.Mapped(p.file)
			continue
		}
		name := ""
		if len(p.names) > 0 {
			name = p.names[0].name
		}
		if !e.Unit(p.file, p.place, name, e.Ev(p.file, 1, p.digest)) {
			continue
		}
		for _, n := range p.names {
			e.Program(p.file, n.name, p.place, e.Ev(p.file, n.line, p.digest))
		}
		w := &walker{e: e, sc: sc, rd: rd, format: format, p: p, byName: byName}
		w.walk(p.toks, p.file, p.digest, 0)
	}
	return e.Finish()
}

type walker struct {
	e      *telescope.Emitter
	sc     *telescope.Scope
	rd     spec.Reader
	format string
	p      *program
	byName map[string]string
}

// walk は、語の列から CALL・COPY・EXEC SQL を読む。file・digest は、語の出どころ（プログラムか登録集）。
func (w *walker) walk(toks []Token, file, digest string, depth int) {
	unit := w.p.file
	for i := 0; i < len(toks); i++ {
		t := toks[i]
		switch {
		case is(t, "CALL") && i+1 < len(toks):
			target := toks[i+1]
			if !target.Lit {
				w.e.Unread(file+":"+strconv.Itoa(t.Line)+" の CALL "+target.Text, "呼び出す先を変数で渡していて、ソースから決まらない")
				continue
			}
			if f, ok := w.byName[strings.ToUpper(target.Text)]; ok {
				w.e.Rel(unit, f, w.e.Ev(file, t.Line, digest), map[string]any{"via": "call", "program": target.Text})
			}
		case is(t, "COPY") && i+1 < len(toks):
			end := i + 1
			for end < len(toks) && toks[end].Text != "." {
				end++
			}
			w.copy(toks[i+1:end], t.Line, file, digest, depth)
			i = end
		case is(t, "EXEC") && i+1 < len(toks) && is(toks[i+1], "SQL"):
			end := i + 2
			for end < len(toks) && !is(toks[end], "END-EXEC") {
				end++
			}
			w.sql(toks[i+2:end], t.Line, file, digest)
			i = end
		}
	}
}

func (w *walker) copy(args []Token, line int, file, digest string, depth int) {
	if len(args) == 0 {
		return
	}
	name := args[0].Text
	// REPLACING ==a== BY ==b== ／ a BY b
	var reps [][2]string
	for i := 1; i < len(args); i++ {
		if !is(args[i], "REPLACING") {
			continue
		}
		for j := i + 1; j+2 < len(args)+1; {
			from, k := operand(args, j)
			if k >= len(args) || !is(args[k], "BY") {
				break
			}
			to, k2 := operand(args, k+1)
			reps = append(reps, [2]string{from, to})
			j = k2
		}
		break
	}
	where := file + ":" + strconv.Itoa(line) + " の COPY " + name
	if depth > 10 {
		w.e.Unread(where, "COPY の入れ子が深すぎる")
		return
	}
	path, b, ok := w.findCopybook(name)
	if !ok {
		w.e.Unread(where, "登録集が copybook_paths に見つからない")
		return
	}
	w.e.Rel(w.p.file, path, w.e.Ev(file, line, digest), map[string]any{"via": "copy"})
	lines, err := Normalize(b, w.rd.Encoding, w.format)
	if err != nil {
		w.e.Unread(path, "文字コードを読めない（"+err.Error()+"）")
		return
	}
	for i := range lines {
		lines[i].Text = replace(lines[i].Text, reps)
	}
	w.walk(Tokenize(lines), path, telescope.Digest(b), depth+1)
}

// operand は、==…== の擬似テキストか、1 語を読む。
func operand(args []Token, i int) (string, int) {
	if i < len(args) && strings.HasPrefix(args[i].Text, "==") {
		var parts []string
		first := strings.TrimPrefix(args[i].Text, "==")
		if strings.HasSuffix(first, "==") && first != "" {
			return strings.TrimSuffix(first, "=="), i + 1
		}
		if first != "" {
			parts = append(parts, first)
		}
		for j := i + 1; j < len(args); j++ {
			t := args[j].Text
			if strings.HasSuffix(t, "==") {
				if s := strings.TrimSuffix(t, "=="); s != "" {
					parts = append(parts, s)
				}
				return strings.Join(parts, " "), j + 1
			}
			parts = append(parts, t)
		}
		return strings.Join(parts, " "), len(args)
	}
	if i < len(args) {
		return args[i].Text, i + 1
	}
	return "", i
}

// replace は、REPLACING の置き換えを、語の境目を守って当てる（大文字と小文字は区別しない）。
func replace(s string, reps [][2]string) string {
	for _, r := range reps {
		if r[0] == "" {
			continue
		}
		up, from := strings.ToUpper(s), strings.ToUpper(r[0])
		var b strings.Builder
		last := 0
		for i := 0; i+len(from) <= len(up); {
			j := strings.Index(up[i:], from)
			if j < 0 {
				break
			}
			j += i
			// :TAG: の形（両端がコロン）は、語の一部を置き換える書き方として、語の境目を見ない。
			partial := strings.HasPrefix(from, ":") && strings.HasSuffix(from, ":") && len(from) > 2
			before := partial || j == 0 || !wordChar(up[j-1])
			after := partial || j+len(from) == len(up) || !wordChar(up[j+len(from)])
			if before && after {
				b.WriteString(s[last:j])
				b.WriteString(r[1])
				last = j + len(from)
				i = last
				continue
			}
			i = j + 1
		}
		b.WriteString(s[last:])
		s = b.String()
	}
	return s
}

func wordChar(c byte) bool {
	return c == '-' || c == '_' || (c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z') || c >= 0x80
}

func (w *walker) findCopybook(name string) (string, []byte, bool) {
	exts := []string{"", ".cpy", ".CPY", ".cbl", ".CBL", ".cob", ".COB"}
	for _, dir := range w.rd.CopybookPaths {
		for _, x := range exts {
			rel := path.Join(dir, name+x)
			b, err := os.ReadFile(filepath.Join(w.sc.Root, filepath.FromSlash(rel)))
			if err == nil {
				return rel, b, true
			}
		}
	}
	return "", nil, false
}

// sql は、埋め込み SQL の操作と表の名前を読む。
func (w *walker) sql(toks []Token, line int, file, digest string) {
	find := func(after string, from int) string {
		for i := from; i+1 < len(toks); i++ {
			if is(toks[i], after) {
				return strings.ToUpper(strings.TrimRight(toks[i+1].Text, ","))
			}
		}
		return ""
	}
	for i, t := range toks {
		var op, table string
		switch {
		case is(t, "SELECT"):
			op, table = "SELECT", find("FROM", i)
		case is(t, "INSERT"):
			op, table = "INSERT", find("INTO", i)
		case is(t, "UPDATE") && i+1 < len(toks):
			op, table = "UPDATE", strings.ToUpper(toks[i+1].Text)
		case is(t, "DELETE"):
			op, table = "DELETE", find("FROM", i)
		default:
			continue
		}
		if table != "" {
			w.e.Effect(w.p.file, "sql", map[string]any{"op": op, "table": table}, w.e.Ev(file, line, digest))
		}
		return
	}
}
