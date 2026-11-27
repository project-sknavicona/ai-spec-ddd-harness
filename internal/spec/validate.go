package spec

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// 閉じた語彙。広げるときは形式の版を上げる。
var (
	Statuses        = []string{"live", "deprecated"}
	Roles           = []string{"stellar-core", "orbital"}
	RelationPattern = []string{"customer-supplier", "conformist", "anticorruption-layer", "open-host-service", "published-language", "shared-kernel", "partnership", "separate-ways"}
	TrSources       = []string{"raw", "upstream"}
	ReaderBy        = []string{"telescope", "visual"}
	TelescopeLangs  = []string{"go", "java", "typescript", "python", "netcobol"}
	Encodings       = []string{"utf-8", "shift_jis", "euc-jp"}
	CobolFormats    = []string{"fixed", "free"}
	ChangeKinds     = []string{"add", "modify", "shrink", "remove"}
	FactKinds       = []string{"component", "relation", "capability", "state", "effect", "authority", "contract", "convention", "translation", "runtime", "trace"}
	LawSelectorKeys = []string{"context", "role", "layer"}
)

var (
	reID    = regexp.MustCompile(`^([A-Z][A-Z0-9]*)-([0-9]{4,})$`)
	reSubID = regexp.MustCompile(`^([A-Z][A-Z0-9]*)-([0-9]{4,})-([0-9]{2,})$`)
)

// Validate は、語彙・ID・参照を確かめる。toolVersion は道具の版。
func Validate(s *Spec, toolVersion string) []Problem {
	v := &validator{s: s}
	v.harness(toolVersion)
	v.duplicates()
	ctx := v.contextMap()
	v.field(ctx)
	v.glossary(ctx)
	vos := v.models(ctx)
	v.relations(ctx, vos)
	flowIDs := v.flows(ctx, vos)
	v.features(ctx, flowIDs)
	v.laws(ctx)
	v.polestars()
	v.changes()
	v.observations()
	sort.SliceStable(v.out, func(i, j int) bool {
		a, b := v.out[i], v.out[j]
		if a.File != b.File {
			return a.File < b.File
		}
		return a.Line < b.Line
	})
	return v.out
}

type validator struct {
	s   *Spec
	out []Problem
}

func (v *validator) add(law string, p Pos, format string, args ...any) {
	v.out = append(v.out, Problem{Law: law, File: p.File, Line: p.Line, Message: fmt.Sprintf(format, args...)})
}

func (v *validator) idPos(id string, fallback string) Pos {
	if p, ok := v.s.IDPos[id]; ok {
		return p
	}
	return Pos{File: fallback}
}

func (v *validator) namePos(kind, name, fallback string) Pos {
	if p, ok := v.s.NamePos[kind+":"+name]; ok {
		return p
	}
	return Pos{File: fallback}
}

func (v *validator) enum(p Pos, what, val string, allowed []string) {
	if val == "" || contains(allowed, val) {
		return
	}
	if what == "status" && (val == "draft" || val == "approved") {
		v.add("SPEC-SCHEMA", p, "status %q は書きません。書く途中か承認済みかは、審査・承認の記録から道具が決めます（status に書くのは live・deprecated だけ。書く途中なら status を書かない）", val)
		return
	}
	v.add("SPEC-SCHEMA", p, "%s %q は使えません（使えるのは %s）", what, val, strings.Join(allowed, "・"))
}

// expectID は、ID の形と種類（接頭辞）を確かめる。parent が空でなければ、下位の ID（REQ-0012-01 など）として親の番号と揃っているかも見る。
func (v *validator) expectID(id, prefix, parent string, p Pos) {
	if id == "" {
		return
	}
	if parent == "" {
		m := reID.FindStringSubmatch(id)
		if m == nil {
			v.add("SPEC-ID", p, "ID %q の形が違います（%s-<4 桁以上の番号>）", id, prefix)
			return
		}
		if m[1] != prefix {
			v.add("SPEC-ID", p, "ID %q の種類が違います（ここでは %s-）", id, prefix)
		}
		return
	}
	m := reSubID.FindStringSubmatch(id)
	if m == nil {
		v.add("SPEC-ID", p, "ID %q の形が違います（%s-<機能仕様の番号>-<2 桁以上の番号>）", id, prefix)
		return
	}
	if m[1] != prefix {
		v.add("SPEC-ID", p, "ID %q の種類が違います（ここでは %s-）", id, prefix)
	}
	if pm := reID.FindStringSubmatch(parent); pm != nil && pm[2] != m[2] {
		v.add("SPEC-ID", p, "ID %q の番号が、機能仕様 %s の番号と揃っていません", id, parent)
	}
}

func (v *validator) harness(toolVersion string) {
	h := v.s.Harness
	if h == nil || h.Value.MinToolVersion == "" {
		return
	}
	need, ok1 := parseVersion(h.Value.MinToolVersion)
	have, ok2 := parseVersion(toolVersion)
	if !ok1 {
		v.add("SPEC-SCHEMA", Pos{File: h.Path}, "min_tool_version %q の形が違います（例：0.1.0）", h.Value.MinToolVersion)
		return
	}
	if ok2 && compareVersion(have, need) < 0 {
		v.add("SPEC-SCHEMA", Pos{File: h.Path}, "道具の版 %s は、min_tool_version %s より古いので使えません", toolVersion, h.Value.MinToolVersion)
	}
}

func (v *validator) duplicates() {
	ids := make([]string, 0, len(v.s.idAll))
	for id := range v.s.idAll {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	for _, id := range ids {
		ps := v.s.idAll[id]
		if len(ps) < 2 {
			continue
		}
		for _, p := range ps[1:] {
			v.add("SPEC-ID", p, "ID %q が重複しています（最初は %s）", id, ps[0])
		}
	}
}

// contextMap は、コンテキストの名前から定義への表を返す。
func (v *validator) contextMap() map[string]Context {
	out := map[string]Context{}
	cm := v.s.ContextMap
	if cm == nil {
		return out
	}
	for _, c := range cm.Value.Contexts {
		p := v.namePos("context", c.Name, cm.Path)
		if _, dup := out[c.Name]; dup {
			v.add("SPEC-ID", p, "コンテキスト %q が重複しています", c.Name)
			continue
		}
		out[c.Name] = c
		v.enum(p, "status", c.Status, Statuses)
		v.enum(p, "role", c.Role, Roles)
	}
	return out
}

func (v *validator) needContext(ctx map[string]Context, name string, p Pos) {
	if name == "" {
		return
	}
	if _, ok := ctx[name]; !ok {
		v.add("SPEC-ID", p, "コンテキスト %q は context-map.yaml にありません", name)
	}
}

func (v *validator) field(ctx map[string]Context) {
	f := v.s.Field
	if f == nil {
		return
	}
	p := Pos{File: f.Path}
	for _, c := range f.Value.Contexts {
		v.needContext(ctx, c, p)
	}
	code := f.Value.Code
	if code == nil {
		return
	}
	for _, r := range code.Readers {
		v.enum(p, "readers の by", r.By, ReaderBy)
		if r.By == "telescope" {
			v.enum(p, "望遠鏡で読む言語", r.Lang, TelescopeLangs)
		}
		v.enum(p, "encoding", r.Encoding, Encodings)
		if r.By == "visual" && len(r.Extensions) == 0 {
			v.add("SPEC-SCHEMA", p, "目視で読む言語 %q には、ファイルの拡張子（extensions）が必要です", r.Lang)
		}
		if r.Lang == "netcobol" {
			v.enum(p, "NetCOBOL の format", r.Format, CobolFormats)
		}
	}
	for _, cc := range code.Contexts {
		v.needContext(ctx, cc.Context, p)
		if c, ok := ctx[cc.Context]; ok && len(c.Layers) > 0 && !contains(c.Layers, cc.Layer) {
			v.add("SPEC-ID", p, "層 %q は、コンテキスト %q の layers にありません", cc.Layer, cc.Context)
		}
	}
}

func (v *validator) glossary(ctx map[string]Context) {
	g := v.s.Glossary
	if g == nil {
		return
	}
	for _, t := range g.Value.Terms {
		for _, m := range t.Meanings {
			v.needContext(ctx, m.Context, Pos{File: g.Path})
		}
	}
}

// models は、値オブジェクトの名前の集まりを返す。
func (v *validator) models(ctx map[string]Context) map[string]bool {
	vos := map[string]bool{}
	for _, m := range v.s.Models {
		p := Pos{File: m.Path}
		dir := path.Base(path.Dir(m.Path))
		if m.Value.Context != "" && m.Value.Context != dir {
			v.add("SPEC-ID", p, "context %q が、置き場所のフォルダー名 %q と違います", m.Value.Context, dir)
		}
		v.needContext(ctx, m.Value.Context, p)
		seen := map[string]bool{}
		for _, vo := range m.Value.ValueObjects {
			if seen[vo.Name] {
				v.add("SPEC-ID", p, "値オブジェクト %q が重複しています", vo.Name)
			}
			seen[vo.Name] = true
			vos[vo.Name] = true
		}
		for _, a := range m.Value.Aggregates {
			for _, inv := range a.Invariants {
				v.expectID(inv.ID, "INV", "", v.idPos(inv.ID, m.Path))
			}
		}
		for _, pol := range m.Value.Policies {
			v.expectID(pol.ID, "POL", "", v.idPos(pol.ID, m.Path))
		}
		for _, e := range m.Value.Events {
			ep := v.namePos("event", e.Name, m.Path)
			if e.Published && len(e.Fields) == 0 {
				v.add("SPEC-SCHEMA", ep, "公開するイベント %s には、中身（fields）が必要です。公開の契約の版を確かめるため（CONTRACT-VERSION）", e.Name)
			}
			if e.Published && e.Version < 1 {
				v.add("SPEC-SCHEMA", ep, "公開するイベント %s には、1 以上の版（version）が必要です", e.Name)
			}
			names := map[string]bool{}
			for _, f := range e.Fields {
				if names[f.Name] {
					v.add("SPEC-ID", ep, "イベント %s の項目 %q が重複しています", e.Name, f.Name)
				}
				names[f.Name] = true
			}
		}
	}
	return vos
}

func (v *validator) relations(ctx map[string]Context, vos map[string]bool) {
	cm := v.s.ContextMap
	if cm == nil {
		return
	}
	for _, r := range cm.Value.Relations {
		p := v.idPos(r.ID, cm.Path)
		v.expectID(r.ID, "REL", "", p)
		v.needContext(ctx, r.Upstream, p)
		v.needContext(ctx, r.Downstream, p)
		v.enum(p, "pattern", r.Pattern, RelationPattern)
		v.enum(p, "status", r.Status, Statuses)
		for _, c := range r.Carries {
			if len(v.s.Models) > 0 && !vos[c] {
				v.add("SPEC-ID", p, "値オブジェクト %q は、どのモデルにもありません", c)
			}
		}
		for _, t := range r.Translations {
			tp := v.idPos(t.ID, cm.Path)
			v.expectID(t.ID, "TR", "", tp)
			v.enum(tp, "source", t.Source, TrSources)
			if t.Value != "" && !contains(r.Carries, t.Value) {
				v.add("SPEC-ID", tp, "変換の値 %q は、関係 %s の carries にありません", t.Value, r.ID)
			}
		}
	}
}

// flows は、流れの ID の集まりを返す。
func (v *validator) flows(ctx map[string]Context, vos map[string]bool) map[string]bool {
	ids := map[string]bool{}
	rels := map[string]Relation{}
	if v.s.ContextMap != nil {
		for _, r := range v.s.ContextMap.Value.Relations {
			rels[r.ID] = r
		}
	}
	for _, f := range v.s.Flows {
		fl := f.Value
		p := v.idPos(fl.ID, f.Path)
		ids[fl.ID] = true
		v.expectID(fl.ID, "FLOW", "", p)
		v.fileMatchesID(f.Path, fl.ID, p)
		v.enum(p, "status", fl.Status, Statuses)
		if fl.Carries != "" && len(v.s.Models) > 0 && !vos[fl.Carries] {
			v.add("SPEC-ID", p, "値オブジェクト %q は、どのモデルにもありません", fl.Carries)
		}
		for i, st := range fl.Steps {
			sp := Pos{File: f.Path}
			v.needContext(ctx, st.Context, sp)
			if i == 0 {
				if st.Via != "" {
					v.add("SPEC-ID", sp, "流れの最初のステップに via は書けません")
				}
				continue
			}
			if st.Via == "" {
				v.add("SPEC-SCHEMA", sp, "流れの %d 番目のステップ（%s）に via がありません", i+1, st.Context)
				continue
			}
			r, ok := rels[st.Via]
			if !ok {
				v.add("SPEC-ID", sp, "関係 %q は context-map.yaml にありません", st.Via)
				continue
			}
			prev := fl.Steps[i-1].Context
			if r.Upstream != prev || r.Downstream != st.Context {
				v.add("SPEC-ID", sp, "関係 %s は %s → %s を結んでいません（%s → %s です）", st.Via, prev, st.Context, r.Upstream, r.Downstream)
			}
		}
		for _, e := range fl.EndToEnd {
			v.expectID(e.ID, "E2E", "", v.idPos(e.ID, f.Path))
		}
	}
	return ids
}

func (v *validator) features(ctx map[string]Context, flowIDs map[string]bool) {
	for _, f := range v.s.Features {
		ft := f.Value
		p := v.idPos(ft.ID, f.Path)
		v.expectID(ft.ID, "FEAT", "", p)
		v.fileMatchesID(f.Path, ft.ID, p)
		v.enum(p, "status", ft.Status, Statuses)
		reqs := map[string]bool{}
		for _, r := range ft.Requirements {
			rp := v.idPos(r.ID, f.Path)
			v.expectID(r.ID, "REQ", ft.ID, rp)
			reqs[r.ID] = true
			if r.Touches == nil {
				continue
			}
			v.needContext(ctx, r.Touches.Context, rp)
			for _, fl := range r.Touches.Flows {
				if !flowIDs[fl] {
					v.add("SPEC-ID", rp, "流れ %q はありません", fl)
				}
			}
			for _, el := range r.Touches.Elements {
				if !v.elementExists(el) {
					v.add("SPEC-ID", rp, "要素 %q は仕様にありません", el)
				}
			}
		}
		for _, a := range ft.Acceptance {
			ap := v.idPos(a.ID, f.Path)
			v.expectID(a.ID, "AC", ft.ID, ap)
			if a.Requirement != "" && !reqs[a.Requirement] {
				v.add("SPEC-ID", ap, "要求 %q は、この機能仕様にありません", a.Requirement)
			}
		}
	}
}

// elementExists は、ID か名前（集約・値オブジェクト・イベント・コマンド・コンテキスト）で要素があるかを見る。
func (v *validator) elementExists(el string) bool {
	if _, ok := v.s.IDPos[el]; ok {
		return true
	}
	for _, k := range []string{"aggregate", "value_object", "event", "command", "context"} {
		if _, ok := v.s.NamePos[k+":"+el]; ok {
			return true
		}
	}
	return false
}

func (v *validator) laws(ctx map[string]Context) {
	l := v.s.Laws
	if l == nil {
		return
	}
	for _, law := range l.Value.Laws {
		p := v.idPos(law.ID, l.Path)
		v.expectID(law.ID, "LAW", "", p)
		if law.Forbid == nil {
			continue
		}
		v.enum(p, "forbid の kind", law.Forbid.Kind, FactKinds)
		for _, sel := range []map[string]string{law.Forbid.Subject, law.Forbid.Object} {
			keys := make([]string, 0, len(sel))
			for k := range sel {
				keys = append(keys, k)
			}
			sort.Strings(keys)
			for _, k := range keys {
				val := sel[k]
				switch k {
				case "context":
					v.needContext(ctx, val, p)
				case "role":
					v.enum(p, "role", val, Roles)
				case "layer":
				default:
					v.add("SPEC-SCHEMA", p, "選び方 %q は使えません（使えるのは %s）", k, strings.Join(LawSelectorKeys, "・"))
				}
			}
		}
	}
}

func (v *validator) polestars() {
	ps := v.s.Polestars
	if ps == nil {
		return
	}
	for _, p := range ps.Value.Polestars {
		if p.Path == "" {
			continue
		}
		if _, err := os.Stat(filepath.Join(v.s.Root, filepath.FromSlash(p.Path))); err != nil {
			v.add("SPEC-ID", Pos{File: ps.Path}, "北極星のファイル %q がありません", p.Path)
		}
	}
}

func (v *validator) changes() {
	for _, c := range v.s.Changes {
		ch := c.Value
		p := v.idPos(ch.ID, c.Path)
		v.expectID(ch.ID, "CHG", "", p)
		v.fileMatchesID(c.Path, ch.ID, p)
		v.enum(p, "kind", ch.Kind, ChangeKinds)
		for _, src := range ch.Sources {
			if strings.HasPrefix(src, "OBS-") {
				if _, ok := v.s.IDPos[src]; !ok {
					v.add("SPEC-ID", p, "観測記録 %q はありません", src)
				}
			}
		}
		for _, a := range ch.Affects {
			if !v.elementExists(a) {
				v.add("SPEC-ID", p, "要素 %q は仕様にありません", a)
			}
		}
	}
}

func (v *validator) observations() {
	for _, o := range v.s.Observations {
		p := v.idPos(o.Value.ID, o.Path)
		v.expectID(o.Value.ID, "OBS", "", p)
		v.fileMatchesID(o.Path, o.Value.ID, p)
		for _, r := range o.Value.RelatesTo {
			if !v.elementExists(r) {
				v.add("SPEC-ID", p, "要素 %q は仕様にありません", r)
			}
		}
	}
}

// fileMatchesID は、ファイル名が ID と揃っているかを見る（FLOW-0001.yaml の中の ID は FLOW-0001）。
func (v *validator) fileMatchesID(file, id string, p Pos) {
	if id == "" {
		return
	}
	base := strings.TrimSuffix(path.Base(file), path.Ext(file))
	if base != id {
		v.add("SPEC-ID", p, "ファイル名 %q と ID %q が揃っていません", path.Base(file), id)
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

func parseVersion(s string) ([3]int, bool) {
	var out [3]int
	parts := strings.Split(strings.TrimPrefix(s, "v"), ".")
	if len(parts) != 3 {
		return out, false
	}
	for i, p := range parts {
		n, err := strconv.Atoi(p)
		if err != nil || n < 0 {
			return out, false
		}
		out[i] = n
	}
	return out, true
}

func compareVersion(a, b [3]int) int {
	for i := 0; i < 3; i++ {
		if a[i] != b[i] {
			if a[i] < b[i] {
				return -1
			}
			return 1
		}
	}
	return 0
}
