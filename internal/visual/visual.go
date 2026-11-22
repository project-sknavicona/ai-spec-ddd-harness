// Package visual は、AI の目視を固定したファイル（.sdh/visual/*.ndjson）を読み、確かめる（03 の「目視の固定」）。
// 道具は AI を呼ばない。目視をやり直すのは、プラグインの skill の役目（05）。
package visual

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
)

// Dir は、目視を置くフォルダー（根からの相対パス）。
const Dir = ".sdh/visual"

// Kinds は、観測事実の種類（03）。
var Kinds = []string{"component", "relation", "capability", "state", "effect", "authority", "contract", "convention", "translation", "runtime", "trace"}

// Entry は、目視の 1 行。
type Entry struct {
	File   string // .sdh/visual/… の相対パス
	Line   int
	Fact   fact.Fact
	Source string // 出典のファイル（根からの相対パス）
	Status string // ok / stale / invalid
	Reason string // stale・invalid の理由
}

const (
	StatusOK      = "ok"
	StatusStale   = "stale"
	StatusInvalid = "invalid"
)

// raw は、AI が書く 1 行の形。id と observer は道具が付けるので、書かなくてよい。
type raw struct {
	Kind      string          `json:"kind"`
	Axis      string          `json:"axis"`
	Subject   string          `json:"subject"`
	Predicate string          `json:"predicate"`
	Content   json.RawMessage `json:"content"`
}

type rawContent struct {
	Value    any `json:"value"`
	Evidence struct {
		Origin string `json:"origin"`
		Source string `json:"source"`
		Digest string `json:"digest"`
	} `json:"evidence"`
}

// Load は、目視のファイルをすべて読み、行ごとに確かめる。
func Load(root string) []Entry {
	files, _ := filepath.Glob(filepath.Join(root, filepath.FromSlash(Dir), "*.ndjson"))
	sort.Strings(files)
	digests := map[string]string{}
	lineCounts := map[string]int{}
	var out []Entry
	for _, abs := range files {
		rel, _ := filepath.Rel(root, abs)
		rel = filepath.ToSlash(rel)
		b, err := os.ReadFile(abs)
		if err != nil {
			out = append(out, Entry{File: rel, Status: StatusInvalid, Reason: "読めない"})
			continue
		}
		sc := bufio.NewScanner(bytes.NewReader(b))
		sc.Buffer(make([]byte, 1024*1024), 16*1024*1024)
		n := 0
		for sc.Scan() {
			n++
			line := strings.TrimSpace(sc.Text())
			if line == "" {
				continue
			}
			out = append(out, check(root, rel, n, line, digests, lineCounts))
		}
	}
	return out
}

func check(root, file string, n int, line string, digests map[string]string, lineCounts map[string]int) Entry {
	e := Entry{File: file, Line: n, Status: StatusInvalid}
	var r raw
	dec := json.NewDecoder(strings.NewReader(line))
	if err := dec.Decode(&r); err != nil {
		e.Reason = "JSON として読めない"
		return e
	}
	var c rawContent
	if err := json.Unmarshal(r.Content, &c); err != nil || len(r.Content) == 0 {
		e.Reason = "content が無いか、形が違う"
		return e
	}
	switch {
	case r.Kind == "" || r.Axis == "" || r.Subject == "" || r.Predicate == "":
		e.Reason = "kind・axis・subject・predicate のどれかが無い"
		return e
	case !contains(Kinds, r.Kind):
		e.Reason = fmt.Sprintf("kind %q は観測事実の種類にない", r.Kind)
		return e
	case c.Evidence.Origin != "visual":
		e.Reason = "evidence.origin は visual でなければならない"
		return e
	case c.Evidence.Source == "" || c.Evidence.Digest == "":
		e.Reason = "evidence の source か digest が無い"
		return e
	}
	src, srcLine := splitSource(c.Evidence.Source)
	e.Source = src
	if strings.Contains(src, "..") || filepath.IsAbs(src) {
		e.Reason = "出典のパスは、根からの相対パスでなければならない"
		return e
	}
	cur, ok := digests[src]
	if !ok {
		b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(src)))
		if err != nil {
			digests[src] = ""
		} else {
			digests[src] = telescope.Digest(b)
			lineCounts[src] = bytes.Count(b, []byte("\n")) + 1
		}
		cur = digests[src]
	}
	if cur == "" {
		e.Reason = "出典のファイル " + src + " が無い"
		return e
	}
	if srcLine < 0 || srcLine > lineCounts[src] {
		e.Reason = fmt.Sprintf("出典の行 %d が、%s に無い", srcLine, src)
		return e
	}
	ev := fact.Evidence{Origin: fact.OriginVisual, Source: c.Evidence.Source, Digest: c.Evidence.Digest, Observer: fmt.Sprintf("%s#%d", file, n)}
	e.Fact = fact.New(r.Kind, r.Axis, r.Subject, r.Predicate, c.Value, ev)
	if c.Evidence.Digest != cur {
		e.Status = StatusStale
		e.Reason = "出典のファイルが、目視の後に変わった"
		return e
	}
	e.Status = StatusOK
	return e
}

func splitSource(s string) (string, int) {
	i := strings.LastIndex(s, ":")
	if i < 0 {
		return s, 0
	}
	n, err := strconv.Atoi(s[i+1:])
	if err != nil {
		return s, 0
	}
	return s[:i], n
}

func contains(xs []string, x string) bool {
	for _, s := range xs {
		if s == x {
			return true
		}
	}
	return false
}

// PlanItem は、目視が要る部分。
type PlanItem struct {
	File   string `json:"file"`
	Digest string `json:"digest"` // 目視の evidence.digest に写す、今の指紋
	Reason string `json:"reason"` // no_visual（目視が無い）/ stale（目視が古い）
}

// Plan は、目視が要るファイルを返す。
// 読み方が目視（by: visual）の言語のファイルで、新しい目視が 1 つも無いもの（no_visual）と、
// 言語に関係なく、古い目視があるもの（stale）。
func Plan(sc *telescope.Scope, visualLangs map[string][]string, entries []Entry) []PlanItem {
	fresh := map[string]bool{}
	stale := map[string]bool{}
	for _, e := range entries {
		switch e.Status {
		case StatusOK:
			fresh[e.Source] = true
		case StatusStale:
			stale[e.Source] = true
		}
	}
	need := map[string]string{}
	for _, f := range sc.Files {
		for _, exts := range visualLangs {
			for _, x := range exts {
				if strings.HasSuffix(strings.ToLower(f), x) && !fresh[f] {
					need[f] = "no_visual"
				}
			}
		}
	}
	for f := range stale {
		need[f] = "stale"
	}
	var out []PlanItem
	for f, why := range need {
		b, err := os.ReadFile(filepath.Join(sc.Root, filepath.FromSlash(f)))
		if err != nil {
			continue
		}
		out = append(out, PlanItem{File: f, Digest: telescope.Digest(b), Reason: why})
	}
	sort.Slice(out, func(i, j int) bool { return out[i].File < out[j].File })
	return out
}
