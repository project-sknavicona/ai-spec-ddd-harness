package telescope

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/encoding"
)

// ReAC は、受入基準の ID（コメントや文字列に書く形）。
var ReAC = regexp.MustCompile(`\bAC-[0-9]{4,}-[0-9]{2,}\b`)

// ReACName は、名前に書く形（多くの言語で名前に - は使えないので _ で区切る。例：test_AC_0012_01、TestAC_0012_01）。
// Java・Python のメソッド名・関数名は小文字で書くのが普通なので、大文字と小文字を区別しない（例：ac_0012_01_rounds、test_ac_0012_01）。
var ReACName = regexp.MustCompile(`(?i)AC_?([0-9]{4,})_([0-9]{2,})`)

// ACIDs は、文字列と名前から受入基準の ID を集める（重複を除き、並べて返す）。
func ACIDs(name string, texts ...string) []string {
	set := map[string]bool{}
	for _, t := range texts {
		for _, id := range ReAC.FindAllString(t, -1) {
			set[id] = true
		}
	}
	if m := ReACName.FindStringSubmatch(name); m != nil {
		set["AC-"+m[1]+"-"+m[2]] = true
	}
	out := make([]string, 0, len(set))
	for id := range set {
		out = append(out, id)
	}
	sort.Strings(out)
	return out
}

// Emitter は、望遠鏡が観測事実を作るときの共通の部分。
// 部品（unit）は言語ごとに決める：Java はパッケージのフォルダー、TypeScript・Python はファイル、NetCOBOL はプログラムのファイル。
type Emitter struct {
	Lang     string
	sc       *Scope
	observer string
	facts    []fact.Fact
	unread   []Unread
	units    map[string]Place
	unmapped map[string]int
	rels     []pendingRel
}

type pendingRel struct {
	from, target string
	ev           fact.Evidence
	extra        map[string]any
}

// NewEmitter は、言語ごとの望遠鏡の共通部分を作る。
func NewEmitter(sc *Scope, lang, toolVersion string) *Emitter {
	return &Emitter{Lang: lang, sc: sc, observer: lang + "-telescope@" + toolVersion, units: map[string]Place{}, unmapped: map[string]int{}}
}

// Files は、視野のファイルのうち、拡張子が exts のどれかのもの。
func (e *Emitter) Files(exts ...string) []string {
	var out []string
	for _, f := range e.sc.Files {
		for _, x := range exts {
			if strings.HasSuffix(strings.ToLower(f), x) {
				out = append(out, f)
				break
			}
		}
	}
	return out
}

// Read は、ファイルを読んで UTF-8 にし、指紋と一緒に返す。読めなければ未観測に記録して false を返す。
func (e *Emitter) Read(rel, enc string) (string, string, bool) {
	b, err := os.ReadFile(filepath.Join(e.sc.Root, filepath.FromSlash(rel)))
	if err != nil {
		e.Unread(rel, "読めない")
		return "", "", false
	}
	s, err := encoding.Decode(b, enc)
	if err != nil {
		e.Unread(rel, "文字コードを読めない（"+err.Error()+"）")
		return "", "", false
	}
	return s, Digest(b), true
}

// Unread は、未観測を記録する。
func (e *Emitter) Unread(what, reason string) {
	e.unread = append(e.unread, Unread{What: what, Reason: reason})
}

// Ev は証拠を作る。
func (e *Emitter) Ev(file string, line int, digest string) fact.Evidence {
	return fact.Evidence{Origin: fact.OriginTelescope, Source: fmt.Sprintf("%s:%d", file, line), Digest: digest, Observer: e.observer}
}

// Mapped は、ファイルがコンテキストに対応しているかを返す。対応していなければ、件数を数える（後で未観測にまとめる）。
func (e *Emitter) Mapped(file string) (Place, bool) {
	p, ok := e.sc.PlaceOf(file)
	if !ok {
		e.unmapped[path.Dir(file)]++
	}
	return p, ok
}

// Unit は部品を登録する。同じ部品が違うコンテキスト・層に対応していれば false。
func (e *Emitter) Unit(unit string, place Place, name string, ev fact.Evidence) bool {
	if prev, ok := e.units[unit]; ok {
		if prev != place {
			e.Unread(ev.Source, fmt.Sprintf("同じ部品 %s の中で、コンテキストか層の対応が違う", unit))
			return false
		}
		return true
	}
	e.units[unit] = place
	e.facts = append(e.facts, fact.New("component", "code", unit, "is_unit",
		map[string]any{"lang": e.Lang, "name": name, "context": place.Context, "layer": place.Layer}, ev))
	return true
}

// Type は、型（クラスなど）の宣言を記録する。
func (e *Emitter) Type(unit, name string, place Place, ev fact.Evidence) {
	e.facts = append(e.facts, fact.New("component", "code", unit+"."+name, "declares_type",
		map[string]any{"name": name, "context": place.Context, "layer": place.Layer, "lang": e.Lang}, ev))
}

// Program は、NetCOBOL のプログラムの宣言を記録する（型の無い言語の、名前の照らし合わせに使う）。
func (e *Emitter) Program(unit, name string, place Place, ev fact.Evidence) {
	e.facts = append(e.facts, fact.New("component", "code", unit+"."+name, "declares_program",
		map[string]any{"name": name, "context": place.Context, "layer": place.Layer, "lang": e.Lang}, ev))
}

// Rel は、依存を記録する。target はリポジトリの中の部品（ファイルかフォルダー）で、Finish で行き先のコンテキストを決める。
func (e *Emitter) Rel(from, target string, ev fact.Evidence, extra map[string]any) {
	e.rels = append(e.rels, pendingRel{from: from, target: target, ev: ev, extra: extra})
}

// Test は、テストと受入基準の結び付きを記録する。
func (e *Emitter) Test(id, test, file string, ev fact.Evidence) {
	e.facts = append(e.facts, fact.New("trace", "test", id, "tested_by",
		map[string]any{"test": test, "file": file, "lang": e.Lang}, ev))
}

// Effect は、外への作用を記録する。
func (e *Emitter) Effect(unit, predicate string, v map[string]any, ev fact.Evidence) {
	e.facts = append(e.facts, fact.New("effect", "data", unit, predicate, v, ev))
}

// Finish は、依存の行き先を決め、対応の無いフォルダーを未観測にまとめ、観測事実を返す。
func (e *Emitter) Finish() ([]fact.Fact, []Unread) {
	seen := map[string]bool{}
	for _, r := range e.rels {
		if r.from == r.target {
			continue
		}
		key := r.from + "→" + r.target
		if seen[key] {
			continue
		}
		seen[key] = true
		from := e.units[r.from]
		v := map[string]any{"target": r.target, "from_context": from.Context, "from_layer": from.Layer}
		to, ok := e.units[r.target]
		if !ok {
			to, ok = e.sc.PlaceOf(r.target)
		}
		if ok {
			v["to_context"] = to.Context
			v["to_layer"] = to.Layer
		}
		for k, x := range r.extra {
			v[k] = x
		}
		e.facts = append(e.facts, fact.New("relation", "dependency", r.from, "depends_on", v, r.ev))
	}
	dirs := make([]string, 0, len(e.unmapped))
	for d := range e.unmapped {
		dirs = append(dirs, d)
	}
	sort.Strings(dirs)
	for _, d := range dirs {
		e.unread = append(e.unread, Unread{
			What:   fmt.Sprintf("%s の %s のコード（%d ファイル）", d, e.Lang, e.unmapped[d]),
			Reason: "コンテキストの対応が無い（field.yaml の code.contexts）",
		})
	}
	fact.Sort(e.facts)
	return e.facts, e.unread
}

// LineAt は、文字列 s の位置 off が何行目か（1 始まり）を返す。
func LineAt(s string, off int) int {
	if off > len(s) {
		off = len(s)
	}
	return strings.Count(s[:off], "\n") + 1
}
