package law

import (
	"fmt"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/flow"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// 計算の段の法則：FLOW-THROUGH と ROUTE-CONSISTENT。

// maxRoutes は、同じ 2 つのコンテキストの間で数える道の上限。超えた分は未観測にする。
const maxRoutes = 64

// buildChain は、コンテキストの並びと、その間の関係から、計算できる道を作る。
// 計算できないときは、理由を返す（その道の計算の段は未観測になる）。
func (w *world) buildChain(value string, ctxs []string, relIDs []string) (flow.Chain, string) {
	var c flow.Chain
	first, ok := w.conv[ctxs[0]+"."+value]
	if !ok {
		return c, fmt.Sprintf("%s の %s に規約（convention）が無い", ctxs[0], value)
	}
	calc, why := flow.ToCalc(first)
	if why != "" {
		return c, ctxs[0] + "：" + why
	}
	c.Hops = append(c.Hops, flow.Hop{Context: ctxs[0], Calc: calc, Raw: true})
	unit := calc.Unit
	for i := 1; i < len(ctxs); i++ {
		model, ok := w.conv[ctxs[i]+"."+value]
		if !ok {
			return c, fmt.Sprintf("%s の %s に規約（convention）が無い", ctxs[i], value)
		}
		conv, raw := model, false
		if t, has := translationFor(w.rels[relIDs[i-1]], value); has {
			conv = flow.Merge(model, t.To)
			raw = t.Source == "raw"
		}
		calc, why := flow.ToCalc(conv)
		if why != "" {
			return c, ctxs[i] + "：" + why
		}
		if unit != "" && calc.Unit != "" && unit != calc.Unit {
			return c, fmt.Sprintf("単位が %s から %s に変わる（単位の換算は、この版では計算できない）", unit, calc.Unit)
		}
		if calc.Unit != "" {
			unit = calc.Unit
		}
		c.Hops = append(c.Hops, flow.Hop{Context: ctxs[i], Calc: calc, Raw: raw})
	}
	return c, ""
}

// rangeFor は、既定の範囲に、視野と流れの search を重ねる（06 の Q6）。
func rangeFor(s *spec.Spec, local *spec.FlowSearch) flow.Range {
	r := flow.DefaultRange
	if s.Field != nil {
		r = overlay(r, s.Field.Value.Search)
	}
	return overlay(r, local)
}

func overlay(r flow.Range, fs *spec.FlowSearch) flow.Range {
	if fs == nil {
		return r
	}
	if fs.Seed != 0 {
		r.Seed = uint64(fs.Seed)
	}
	if fs.MinLines > 0 {
		r.MinLines = fs.MinLines
	}
	if fs.MaxLines > 0 {
		r.MaxLines = fs.MaxLines
	}
	if fs.MinValue > 0 {
		r.MinValue = flow.FromFloat(fs.MinValue)
	}
	if fs.MaxValue > 0 {
		r.MaxValue = flow.FromFloat(fs.MaxValue)
	}
	if fs.Trials > 0 {
		r.Trials = fs.Trials
	}
	if r.MaxLines < r.MinLines {
		r.MaxLines = r.MinLines
	}
	return r
}

func inputsFor(chains []flow.Chain, r flow.Range) ([][]flow.Amount, int) {
	var scales []int
	for _, c := range chains {
		scales = append(scales, c.Scales()...)
	}
	b := flow.BoundaryInputs(scales)
	return append(b, flow.RandomInputs(r)...), len(b)
}

func floats(as []flow.Amount) []float64 {
	out := make([]float64, len(as))
	for i, a := range as {
		out[i] = a.Float()
	}
	return out
}

// ---- FLOW-THROUGH ----

type flowThrough struct{}

func (flowThrough) ID() string { return "FLOW-THROUGH" }

func (flowThrough) Check(in Input) Result {
	w := newWorld(in)
	var res Result
	for _, f := range in.Spec.Flows {
		fl := f.Value
		if len(fl.EndToEnd) == 0 || len(fl.Steps) == 0 {
			continue
		}
		ctxs := make([]string, len(fl.Steps))
		var vias []string
		broken := false
		for i, st := range fl.Steps {
			ctxs[i] = st.Context
			if i > 0 {
				if _, ok := w.rels[st.Via]; !ok {
					broken = true // 参照の誤りは SPEC-ID が出す
				}
				vias = append(vias, st.Via)
			}
		}
		if broken {
			continue
		}
		chain, why := w.buildChain(fl.Carries, ctxs, vias)
		if why != "" {
			res.Unobserved = append(res.Unobserved, report.Unobserved{
				What: fl.ID + " の計算（FLOW-THROUGH）", Reason: why,
			})
			continue
		}
		res.Assumptions = appendOnce(res.Assumptions, AssumeFlowsComplete)
		rng := rangeFor(in.Spec, fl.Search)
		inputs, nb := inputsFor([]flow.Chain{chain}, rng)
		last := len(ctxs) - 1
		subjects := append([]string{fl.ID}, vias...)
		for _, c := range ctxs {
			subjects = append(subjects, c+"."+fl.Carries)
		}
		for _, e := range fl.EndToEnd {
			tol := flow.FromFloat(e.Tolerance)
			o := flow.Search([]flow.Chain{chain}, inputs, tol, func(v [][]flow.Amount) flow.Amount {
				return flow.Abs(v[0][last] - v[0][0])
			})
			if o.Counter == nil {
				res.Assumptions = append(res.Assumptions, fmt.Sprintf("%s の %s（FLOW-THROUGH）は、境目の値 %d 組と、%s で試し、反例なし", fl.ID, e.ID, nb, rng.Describe()))
				continue
			}
			ce := map[string]any{"lines": floats(o.Counter)}
			for i, c := range ctxs {
				ce[c] = o.CounterAt[0][i].Float()
			}
			res.Findings = append(res.Findings, report.Finding{
				Law: "FLOW-THROUGH", Gap: report.GapPath, Severity: report.SeverityError,
				Degree: o.MaxDev.Float(), Strength: report.StrengthVerified,
				Message: fmt.Sprintf("%s の通しの約束 %s（ずれ %s 以内）が破れます。%s が %s、%s が %s です",
					fl.ID, e.ID, flow.FromFloat(e.Tolerance), ctxs[0], o.CounterAt[0][0], ctxs[last], o.CounterAt[0][last]),
				Question:       fmt.Sprintf("%s の端数処理を %s と揃えない理由はありますか。揃えないなら、通しの約束の許容差を見直しますか", ctxs[last], ctxs[0]),
				Counterexample: ce,
				Facts:          w.facts(subjects...),
				Trace:          traces(w.pos(fl.ID), w.pos(e.ID)),
			})
		}
	}
	return res
}

// ---- ROUTE-CONSISTENT ----

type routeConsistent struct{}

func (routeConsistent) ID() string { return "ROUTE-CONSISTENT" }

type edge struct{ to, rel string }

func (routeConsistent) Check(in Input) Result {
	w := newWorld(in)
	var res Result

	// 値ごとに、その値を運ぶ関係でグラフを作る。
	var values []string
	graphs := map[string]map[string][]edge{}
	for _, r := range w.relList {
		carried := append([]string{}, r.Carries...)
		for _, t := range r.Translations {
			carried = append(carried, t.Value)
		}
		for _, v := range carried {
			g, ok := graphs[v]
			if !ok {
				g = map[string][]edge{}
				graphs[v] = g
				values = append(values, v)
			}
			dup := false
			for _, e := range g[r.Upstream] {
				if e.rel == r.ID {
					dup = true
				}
			}
			if !dup {
				g[r.Upstream] = append(g[r.Upstream], edge{to: r.Downstream, rel: r.ID})
			}
		}
	}

	var ctxNames []string
	if in.Spec.ContextMap != nil {
		for _, c := range in.Spec.ContextMap.Value.Contexts {
			ctxNames = append(ctxNames, c.Name)
		}
	}
	rng := rangeFor(in.Spec, nil)
	for _, v := range values {
		g := graphs[v]
		for _, a := range ctxNames {
			routes := map[string][]route{}
			var targets []string
			var walk func(cur string, r route, seen map[string]bool)
			walk = func(cur string, r route, seen map[string]bool) {
				for _, e := range g[cur] {
					if seen[e.to] {
						continue
					}
					nr := route{ctxs: append(append([]string{}, r.ctxs...), e.to), rels: append(append([]string{}, r.rels...), e.rel)}
					if _, ok := routes[e.to]; !ok {
						targets = append(targets, e.to)
					}
					if len(routes[e.to]) <= maxRoutes {
						routes[e.to] = append(routes[e.to], nr)
					}
					seen[e.to] = true
					walk(e.to, nr, seen)
					delete(seen, e.to)
				}
			}
			walk(a, route{ctxs: []string{a}}, map[string]bool{a: true})
			for _, b := range targets {
				rs := routes[b]
				if len(rs) < 2 {
					continue
				}
				what := fmt.Sprintf("%s から %s への %s の道（ROUTE-CONSISTENT）", a, b, v)
				if len(rs) > maxRoutes {
					res.Unobserved = append(res.Unobserved, report.Unobserved{What: what, Reason: fmt.Sprintf("道が %d 本を超える", maxRoutes)})
					continue
				}
				chains := make([]flow.Chain, len(rs))
				why := ""
				for i, r := range rs {
					chains[i], why = w.buildChain(v, r.ctxs, r.rels)
					if why != "" {
						break
					}
				}
				if why != "" {
					res.Unobserved = append(res.Unobserved, report.Unobserved{What: what, Reason: why})
					continue
				}
				res.Assumptions = appendOnce(res.Assumptions, AssumeFlowsComplete)
				inputs, nb := inputsFor(chains, rng)
				o := flow.Search(chains, inputs, 0, func(vals [][]flow.Amount) flow.Amount {
					lo, hi := vals[0][len(vals[0])-1], vals[0][len(vals[0])-1]
					for _, x := range vals[1:] {
						end := x[len(x)-1]
						if end < lo {
							lo = end
						}
						if end > hi {
							hi = end
						}
					}
					return hi - lo
				})
				if o.Counter == nil {
					res.Assumptions = append(res.Assumptions, fmt.Sprintf("%s から %s への %s の %d 本の道（ROUTE-CONSISTENT）は、境目の値 %d 組と、%s で試し、反例なし", a, b, v, len(rs), nb, rng.Describe()))
					continue
				}
				var paths []map[string]any
				var labels, rels []string
				subjects := []string{}
				for i, r := range rs {
					end := o.CounterAt[i][len(o.CounterAt[i])-1]
					label := strings.Join(r.ctxs, "→")
					paths = append(paths, map[string]any{"route": label, "value": end.Float()})
					labels = append(labels, fmt.Sprintf("%s で %s", label, end))
					rels = append(rels, r.rels...)
					for _, c := range r.ctxs {
						subjects = append(subjects, c+"."+v)
					}
				}
				subjects = append(subjects, rels...)
				var tr []string
				seen := map[string]bool{}
				for _, id := range rels {
					if !seen[id] {
						seen[id] = true
						tr = append(tr, w.pos(id))
					}
				}
				res.Findings = append(res.Findings, report.Finding{
					Law: "ROUTE-CONSISTENT", Gap: report.GapRoute, Severity: report.SeverityError,
					Degree: o.MaxDev.Float(), Strength: report.StrengthVerified,
					Message:        fmt.Sprintf("%s から %s への %s は、通る道によって結果が変わります（%s）", a, b, v, strings.Join(labels, "、")),
					Question:       fmt.Sprintf("%s が %s の値を受け取る道は、どれが正しいですか。道ごとに結果が違ってよい理由はありますか", b, v),
					Counterexample: map[string]any{"lines": floats(o.Counter), "paths": paths},
					Facts:          w.facts(subjects...),
					Trace:          traces(tr...),
				})
			}
		}
	}
	return res
}

type route struct {
	ctxs []string
	rels []string
}
