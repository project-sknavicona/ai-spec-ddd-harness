// Package typescript は TypeScript の望遠鏡。字句解析で、法則に要る観測事実だけを読む。
// 部品はファイル（モジュール）。import・export … from・require・import(…) を依存として読み、
// tsconfig.json の baseUrl と paths（パスの別名）を解決する。
package typescript

import (
	"encoding/json"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/clex"
)

var exts = []string{".ts", ".tsx", ".mts", ".cts"}

// Observe は、視野の TypeScript のファイルを読む。
func Observe(sc *telescope.Scope, rd spec.Reader, toolVersion string) ([]fact.Fact, []telescope.Unread) {
	e := telescope.NewEmitter(sc, "typescript", toolVersion)
	files := e.Files(append(append([]string{}, exts...), ".vue")...)
	exists := map[string]bool{}
	for _, f := range sc.Files {
		exists[f] = true
	}
	cfg := loadTsconfig(sc.Root, rd.Tsconfig, e)
	r := &resolver{exists: exists, cfg: cfg}
	for _, f := range files {
		src, digest, ok := e.Read(f, rd.Encoding)
		if !ok {
			continue
		}
		if strings.HasSuffix(f, ".vue") {
			src = vueScript(src)
		}
		toks := clex.Lex(src, clex.Options{Templates: true, Regex: true})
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
		if !e.Unit(f, place, path.Base(f), e.Ev(f, 1, digest)) {
			continue
		}
		if test {
			tests(e, f, digest, toks)
			continue
		}
		code := clex.Code(toks)
		for i := 0; i < len(code); i++ {
			t := code[i]
			if t.Kind != clex.Ident || (i > 0 && code[i-1].Text == ".") {
				continue
			}
			switch t.Text {
			case "class", "interface", "enum", "type":
				if i+1 < len(code) && code[i+1].Kind == clex.Ident && (t.Text != "type" || (i+2 < len(code) && (code[i+2].Text == "=" || code[i+2].Text == "<"))) {
					e.Type(f, code[i+1].Text, place, e.Ev(f, code[i+1].Line, digest))
				}
			case "import", "export":
				// import … from 'x' ／ import 'x' ／ export … from 'x'。文の終わり（; か、次の import・export）までに from か文字列を探す。
				if t.Text == "import" && i+1 < len(code) && code[i+1].Text == "(" {
					dynamicImport(e, r, f, digest, code, i)
					continue
				}
				for j := i + 1; j < len(code); j++ {
					if code[j].Text == ";" || (j > i+1 && code[j].Kind == clex.Ident && (code[j].Text == "import" || code[j].Text == "export") && code[j-1].Text != ".") {
						break
					}
					if code[j].Kind == clex.String && (j == i+1 || code[j-1].Text == "from") {
						rel(e, r, f, digest, code[j].Text, code[j].Line)
						break
					}
				}
			case "require":
				if i+2 < len(code) && code[i+1].Text == "(" {
					// require('x') だけを読む。require('./' + name) のように式なら、読み込む先は決まらない
					if code[i+2].Kind == clex.String && i+3 < len(code) && code[i+3].Text == ")" {
						rel(e, r, f, digest, code[i+2].Text, code[i+2].Line)
					} else {
						e.Unread(f+":"+itoa(t.Line)+" の require", "読み込む先が変数で、ソースから決まらない")
					}
				}
			}
		}
	}
	return e.Finish()
}

func dynamicImport(e *telescope.Emitter, r *resolver, f, digest string, code []clex.Token, i int) {
	if i+2 < len(code) && code[i+2].Kind == clex.String && i+3 < len(code) && code[i+3].Text == ")" {
		rel(e, r, f, digest, code[i+2].Text, code[i+2].Line)
		return
	}
	e.Unread(f+":"+itoa(code[i].Line)+" の import(…)", "読み込む先が変数で、ソースから決まらない")
}

func rel(e *telescope.Emitter, r *resolver, f, digest, spec string, line int) {
	target, why := r.resolve(f, spec)
	if why != "" {
		e.Unread(f+":"+itoa(line)+" の import "+spec, why)
		return
	}
	if target != "" {
		e.Rel(f, target, e.Ev(f, line, digest), nil)
	}
}

type tsconfig struct {
	BaseURL string              `json:"baseUrl"`
	Paths   map[string][]string `json:"paths"`
	dir     string
}

var reTrailingComma = regexp.MustCompile(`,(\s*[}\]])`)

func loadTsconfig(root, rel string, e *telescope.Emitter) *tsconfig {
	if rel == "" {
		rel = "tsconfig.json"
	}
	b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(rel)))
	if err != nil {
		return nil
	}
	// tsconfig.json はコメントと末尾のカンマを許すので、取り除いてから読む。
	var sb strings.Builder
	for _, t := range clex.Lex(string(b), clex.Options{}) {
		switch t.Kind {
		case clex.Comment:
		case clex.String:
			q, _ := json.Marshal(t.Text)
			sb.Write(q)
		default:
			sb.WriteString(t.Text)
		}
		sb.WriteByte(' ')
	}
	clean := reTrailingComma.ReplaceAllString(sb.String(), "$1")
	var raw struct {
		CompilerOptions tsconfig `json:"compilerOptions"`
	}
	if err := json.Unmarshal([]byte(clean), &raw); err != nil {
		e.Unread(rel, "tsconfig.json を読めない（パスの別名を解決できない）")
		return nil
	}
	c := raw.CompilerOptions
	c.dir = path.Dir(rel)
	return &c
}

type resolver struct {
	exists map[string]bool
	cfg    *tsconfig
}

// resolve は、import の指定をリポジトリの中のファイルにする。
// 外のパッケージ（node_modules）は "" を返す（依存として数えない）。解決できない別名は理由を返す。
func (r *resolver) resolve(from, s string) (string, string) {
	if strings.HasPrefix(s, "./") || strings.HasPrefix(s, "../") || s == "." || s == ".." {
		if f := r.file(path.Join(path.Dir(from), s)); f != "" {
			return f, ""
		}
		return "", "読み込む先のファイルが視野に無い"
	}
	if r.cfg != nil {
		for pat, targets := range r.cfg.Paths {
			rest, ok := matchAlias(pat, s)
			if !ok {
				continue
			}
			for _, t := range targets {
				p := path.Join(r.cfg.dir, r.cfg.BaseURL, strings.Replace(t, "*", rest, 1))
				if f := r.file(p); f != "" {
					return f, ""
				}
			}
			return "", "tsconfig.json のパスの別名 " + pat + " で解決できない"
		}
		if r.cfg.BaseURL != "" {
			if f := r.file(path.Join(r.cfg.dir, r.cfg.BaseURL, s)); f != "" {
				return f, ""
			}
		}
	}
	return "", "" // 外のパッケージ
}

func matchAlias(pat, s string) (string, bool) {
	if i := strings.Index(pat, "*"); i >= 0 {
		pre, suf := pat[:i], pat[i+1:]
		if strings.HasPrefix(s, pre) && strings.HasSuffix(s, suf) && len(s) >= len(pre)+len(suf) {
			return s[len(pre) : len(s)-len(suf)], true
		}
		return "", false
	}
	return "", pat == s
}

func (r *resolver) file(p string) string {
	p = path.Clean(p)
	cands := []string{p}
	for _, x := range exts {
		cands = append(cands, p+x)
	}
	cands = append(cands, p+".d.ts")
	for _, x := range exts {
		cands = append(cands, p+"/index"+x)
	}
	// .js と書いて .ts を指す書き方（ESM）にも対応する
	if strings.HasSuffix(p, ".js") {
		base := strings.TrimSuffix(p, ".js")
		cands = append(cands, base+".ts", base+".tsx")
	}
	for _, c := range cands {
		if r.exists[c] {
			return c
		}
	}
	return ""
}

func isTestFile(f string) bool {
	base := path.Base(f)
	for _, x := range exts {
		if strings.HasSuffix(base, ".test"+x) || strings.HasSuffix(base, ".spec"+x) {
			return true
		}
	}
	return strings.Contains("/"+f, "/__tests__/")
}

// tests は、describe・it・test の呼び出しと、受入基準の ID を読む。
// ID は、呼び出しの最初の文字列（テストの名前）と、直前のコメントから集める。describe の名前に書いた ID は、中のテストすべてに付く。
func tests(e *telescope.Emitter, f, digest string, toks []clex.Token) {
	var comments []string
	type scope struct {
		ids   []string
		depth int
	}
	var stack []scope
	depth := 0
	for i := 0; i < len(toks); i++ {
		t := toks[i]
		switch {
		case t.Kind == clex.Comment:
			comments = append(comments, t.Text)
			continue
		case t.Kind == clex.Punct && t.Text == "{":
			depth++
		case t.Kind == clex.Punct && t.Text == "}":
			depth--
			for len(stack) > 0 && stack[len(stack)-1].depth > depth {
				stack = stack[:len(stack)-1]
			}
		case t.Kind == clex.Ident && (t.Text == "describe" || t.Text == "it" || t.Text == "test") &&
			i+2 < len(toks) && toks[i+1].Text == "(" && (toks[i+2].Kind == clex.String || toks[i+2].Kind == clex.Template):
			name := toks[i+2].Text
			ids := telescope.ACIDs("", append([]string{name}, comments...)...)
			if t.Text == "describe" {
				stack = append(stack, scope{ids: ids, depth: depth + 1})
			} else {
				for _, s := range stack {
					ids = append(ids, s.ids...)
				}
				seen := map[string]bool{}
				for _, id := range ids {
					if !seen[id] {
						seen[id] = true
						e.Test(id, name, f, e.Ev(f, t.Line, digest))
					}
				}
			}
		}
		comments = nil
	}
}

func itoa(n int) string { return strconv.Itoa(n) }

var reVueScript = regexp.MustCompile(`(?is)<script\b[^>]*>(.*?)</script>`)

// vueScript は、Vue の単一ファイル部品（.vue）から <script> の中だけを残し、ほかを空白にする（行の番号は変えない）。
// <template> と <style> は TypeScript ではないので読まない。<script setup lang="ts"> と <script lang="ts"> の両方を読む。
func vueScript(src string) string {
	out := []byte(src)
	keep := make([]bool, len(src))
	for _, m := range reVueScript.FindAllStringSubmatchIndex(src, -1) {
		for i := m[2]; i < m[3]; i++ {
			keep[i] = true
		}
	}
	for i := range out {
		if !keep[i] && out[i] != '\n' {
			out[i] = ' '
		}
	}
	return string(out)
}
