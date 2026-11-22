package law

import (
	"fmt"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/flow"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// 通しのずれ・経路のずれの法則（03）。
// 照合の段（FLOW-PAIR・FLOW-UNTRANSLATED・ROUTE-DECL）は規約を文字として比べ、すべての規約のキーを見る。
// 計算の段（FLOW-THROUGH・ROUTE-CONSISTENT）は実際に計算して反例を探し、計算できる規約（金額の端数処理）だけを見る。

// AssumeFlowsComplete は、流れの法則が置く仮定（03 の P6 の例）。
const AssumeFlowsComplete = "流れの宣言に漏れが無い"

// world は、流れの法則が使う仕様の索引。
type world struct {
	s       *spec.Spec
	rels    map[string]spec.Relation
	relList []spec.Relation
	conv    map[string]map[string]string // "ctx.VO" → 規約
	factIDs map[string][]string          // 主語 → 観測事実の ID
}

func newWorld(in Input) *world {
	w := &world{s: in.Spec, rels: map[string]spec.Relation{}, conv: map[string]map[string]string{}, factIDs: map[string][]string{}}
	if in.Spec.ContextMap != nil {
		w.relList = in.Spec.ContextMap.Value.Relations
		for _, r := range w.relList {
			w.rels[r.ID] = r
		}
	}
	for _, m := range in.Spec.Models {
		for _, vo := range m.Value.ValueObjects {
			if len(vo.Convention) > 0 {
				w.conv[m.Value.Context+"."+vo.Name] = vo.Convention
			}
		}
	}
	for _, f := range in.Facts {
		w.factIDs[f.Subject] = append(w.factIDs[f.Subject], f.ID)
	}
	return w
}

func (w *world) pos(id string) string {
	if p, ok := w.s.IDPos[id]; ok {
		return p.String()
	}
	return ""
}

func (w *world) voPos(ctx, vo string) string {
	for _, m := range w.s.Models {
		if m.Value.Context == ctx {
			if p, ok := w.s.NamePos["value_object:"+vo]; ok && p.File == m.Path {
				return p.String()
			}
			return m.Path
		}
	}
	return ""
}

// facts は、主語ごとの観測事実の ID を、重複を除いて並べて返す。
func (w *world) facts(subjects ...string) []string {
	seen := map[string]bool{}
	var out []string
	for _, s := range subjects {
		for _, id := range w.factIDs[s] {
			if !seen[id] {
				seen[id] = true
				out = append(out, id)
			}
		}
	}
	sort.Strings(out)
	return out
}

func traces(ps ...string) []string {
	var out []string
	for _, p := range ps {
		if p != "" {
			out = append(out, p)
		}
	}
	return out
}

// translationFor は、関係の、値 v の変換を返す（最初のもの）。
func translationFor(r spec.Relation, v string) (spec.Translation, bool) {
	for _, t := range r.Translations {
		if t.Value == v {
			return t, true
		}
	}
	return spec.Translation{}, false
}

func formatConv(keys []string, c map[string]string) string {
	parts := make([]string, 0, len(keys))
	for _, k := range keys {
		parts = append(parts, k+": "+c[k])
	}
	return strings.Join(parts, ", ")
}

// ---- FLOW-PAIR ----

type flowPair struct{}

func (flowPair) ID() string { return "FLOW-PAIR" }

func (flowPair) Check(in Input) Result {
	w := newWorld(in)
	var res Result
	for _, r := range w.relList {
		for _, t := range r.Translations {
			for _, side := range []struct {
				name, ctx string
				decl      map[string]string
			}{{"from", r.Upstream, t.From}, {"to", r.Downstream, t.To}} {
				model, ok := w.conv[side.ctx+"."+t.Value]
				if !ok {
					res.Unobserved = append(res.Unobserved, report.Unobserved{
						What:   fmt.Sprintf("%s の %s の照合（FLOW-PAIR）", t.ID, side.name),
						Reason: fmt.Sprintf("%s の %s に規約（convention）が無い", side.ctx, t.Value),
					})
					continue
				}
				keys := flow.Diff(side.decl, model)
				if len(keys) == 0 {
					continue
				}
				res.Findings = append(res.Findings, report.Finding{
					Law: "FLOW-PAIR", Gap: report.GapPath, Severity: report.SeverityError,
					Degree: float64(len(keys)), Strength: report.StrengthVerified,
					Message: fmt.Sprintf("%s の %s（%s）が、%s の %s の規約（%s）と違います",
						t.ID, side.name, formatConv(keys, side.decl), side.ctx, t.Value, formatConv(keys, model)),
					Question: "変換の宣言と、モデルの規約のどちらが正しいですか。モデルの規約を変えたなら、変換も直しますか",
					Facts:    w.facts(t.ID, side.ctx+"."+t.Value),
					Trace:    traces(w.pos(t.ID), w.voPos(side.ctx, t.Value)),
				})
			}
		}
	}
	return res
}

// ---- FLOW-UNTRANSLATED ----

type flowUntranslated struct{}

func (flowUntranslated) ID() string { return "FLOW-UNTRANSLATED" }

func (flowUntranslated) Check(in Input) Result {
	w := newWorld(in)
	var res Result
	for _, f := range in.Spec.Flows {
		fl := f.Value
		ran := false
		for i := 1; i < len(fl.Steps); i++ {
			prev, cur := fl.Steps[i-1].Context, fl.Steps[i].Context
			r, ok := w.rels[fl.Steps[i].Via]
			if !ok {
				continue // 参照の誤りは SPEC-ID が出す
			}
			up, okU := w.conv[prev+"."+fl.Carries]
			down, okD := w.conv[cur+"."+fl.Carries]
			if !okU || !okD {
				missing := prev
				if okU {
					missing = cur
				}
				res.Unobserved = append(res.Unobserved, report.Unobserved{
					What:   fmt.Sprintf("%s の %s → %s の照合（FLOW-UNTRANSLATED）", fl.ID, prev, cur),
					Reason: fmt.Sprintf("%s の %s に規約（convention）が無い", missing, fl.Carries),
				})
				continue
			}
			ran = true
			changed := flow.Diff(up, down)
			if len(changed) == 0 {
				continue
			}
			t, has := translationFor(r, fl.Carries)
			var uncovered []string
			if has {
				for _, k := range changed {
					_, inFrom := t.From[k]
					_, inTo := t.To[k]
					if !inFrom && !inTo {
						uncovered = append(uncovered, k)
					}
				}
			} else {
				uncovered = changed
			}
			if len(uncovered) == 0 {
				continue
			}
			msg := fmt.Sprintf("%s の %s → %s で、%s の規約（%s → %s）が変わるのに、関係 %s に変換がありません",
				fl.ID, prev, cur, fl.Carries, formatConv(uncovered, up), formatConv(uncovered, down), r.ID)
			if has {
				msg = fmt.Sprintf("%s の %s → %s で、%s の規約（%s → %s）が変わるのに、変換 %s に書かれていません",
					fl.ID, prev, cur, fl.Carries, formatConv(uncovered, up), formatConv(uncovered, down), t.ID)
			}
			res.Findings = append(res.Findings, report.Finding{
				Law: "FLOW-UNTRANSLATED", Gap: report.GapPath, Severity: report.SeverityError,
				Degree: float64(len(uncovered)), Strength: report.StrengthVerified,
				Message:  msg,
				Question: fmt.Sprintf("%s と %s で %s の規約が違うのは意図したものですか。意図したなら、どう移すかを変換に書けますか", prev, cur, fl.Carries),
				Facts:    w.facts(fl.ID, r.ID, prev+"."+fl.Carries, cur+"."+fl.Carries),
				Trace:    traces(w.pos(fl.ID), w.pos(r.ID)),
			})
		}
		if ran {
			res.Assumptions = appendOnce(res.Assumptions, AssumeFlowsComplete)
		}
	}
	return res
}

// ---- ROUTE-DECL ----

type routeDecl struct{}

func (routeDecl) ID() string { return "ROUTE-DECL" }

func (routeDecl) Check(in Input) Result {
	w := newWorld(in)
	var res Result
	for _, r := range w.relList {
		byValue := map[string][]spec.Translation{}
		var order []string
		for _, t := range r.Translations {
			if _, seen := byValue[t.Value]; !seen {
				order = append(order, t.Value)
			}
			byValue[t.Value] = append(byValue[t.Value], t)
		}
		for _, v := range order {
			ts := byValue[v]
			for _, t := range ts[1:] {
				if sameTranslation(ts[0], t) {
					continue
				}
				res.Findings = append(res.Findings, report.Finding{
					Law: "ROUTE-DECL", Gap: report.GapRoute, Severity: report.SeverityError,
					Degree: 1, Strength: report.StrengthVerified,
					Message:  fmt.Sprintf("関係 %s に、%s の変換 %s と %s が、互いに違う内容で宣言されています", r.ID, v, ts[0].ID, t.ID),
					Question: "どちらの変換が正しいですか。使い分けがあるなら、関係を分けて宣言できますか",
					Facts:    w.facts(ts[0].ID, t.ID),
					Trace:    traces(w.pos(ts[0].ID), w.pos(t.ID)),
				})
			}
		}
	}
	return res
}

func sameTranslation(a, b spec.Translation) bool {
	return a.Source == b.Source && sameMap(a.From, b.From) && sameMap(a.To, b.To)
}

func sameMap(a, b map[string]string) bool {
	if len(a) != len(b) {
		return false
	}
	for k, v := range a {
		if b[k] != v {
			return false
		}
	}
	return true
}

func appendOnce(xs []string, x string) []string {
	for _, s := range xs {
		if s == x {
			return xs
		}
	}
	return append(xs, x)
}
