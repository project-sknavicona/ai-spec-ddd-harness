// Package impact は、影響範囲を求める（04 の「影響範囲」）。
// 影響範囲は予測ではなく、今の仕様と観測事実のつながりからたどった結果。たどり着けないものに影響が無いとは言わない。
package impact

import (
	"fmt"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// Result は影響範囲。
type Result struct {
	Origin      []string `json:"origin"`
	Spec        []string `json:"spec"` // 影響ありの仕様の要素
	Code        []string `json:"code"` // 影響ありのコード（出どころ付き）
	Tests       []string `json:"tests"`
	Untraceable []string `json:"untraceable"` // たどれない部分
	NonClaims   []string `json:"non_claims"`
}

type graph struct {
	edges map[string]map[string]bool
}

// add は、a を変えると b に影響が及ぶ、という向きのつながりを足す。
func (g *graph) add(a, b string) {
	if a == "" || b == "" || a == b {
		return
	}
	if g.edges[a] == nil {
		g.edges[a] = map[string]bool{}
	}
	g.edges[a][b] = true
	if g.edges[b] == nil {
		g.edges[b] = map[string]bool{}
	}
}

// 節点の名前：仕様の ID はそのまま、コンテキストは ctx:、名前で呼ぶ要素は el:ctx.Name、コードは code:、テストは test:。
func ctxN(c string) string { return "ctx:" + c }

// Compute は、起点（変更要求の ID か、仕様の要素の ID・名前）から影響範囲を求める。
func Compute(s *spec.Spec, facts []fact.Fact, unobserved []report.Unobserved, origin string) (*Result, error) {
	g := &graph{edges: map[string]map[string]bool{}}
	names := map[string][]string{} // 名前 → 節点（同じ名前が複数のコンテキストにあり得る）
	if cm := s.ContextMap; cm != nil {
		for _, r := range cm.Value.Relations {
			// 関係を変えると、下流が受け取るものが変わる。上流には及ばないので、下流にだけつなぐ。
			g.add(r.ID, ctxN(r.Downstream))
			for _, t := range r.Translations {
				g.add(t.ID, r.ID)
				g.add(t.ID, ctxN(r.Downstream))
			}
		}
	}
	for _, m := range s.Models {
		ctx := m.Value.Context
		for _, a := range m.Value.Aggregates {
			n := "el:" + ctx + "." + a.Name
			names[a.Name] = append(names[a.Name], n)
			for _, inv := range a.Invariants {
				g.add(inv.ID, n)
			}
			g.add(n, ctxN(ctx))
		}
		for _, vo := range m.Value.ValueObjects {
			n := "el:" + ctx + "." + vo.Name
			names[vo.Name] = append(names[vo.Name], n)
			g.add(n, ctxN(ctx))
		}
		for _, p := range m.Value.Policies {
			g.add(p.ID, ctxN(ctx))
		}
	}
	for _, f := range s.Flows {
		for _, st := range f.Value.Steps {
			if st.Via != "" {
				g.add(st.Via, f.Value.ID) // 関係を変えると、それを通る流れに及ぶ
			}
		}
		for _, e := range f.Value.EndToEnd {
			g.add(f.Value.ID, e.ID)
		}
	}
	for _, f := range s.Features {
		for _, r := range f.Value.Requirements {
			g.add(f.Value.ID, r.ID)
			if t := r.Touches; t != nil {
				// 流れや要素を変えると、それに触れる機能仕様に及ぶ（逆向きにはたどらない）
				for _, fl := range t.Flows {
					g.add(fl, f.Value.ID)
				}
				for _, el := range t.Elements {
					if _, ok := s.IDPos[el]; ok {
						g.add(el, f.Value.ID)
					}
					for _, n := range names[el] {
						g.add(n, f.Value.ID)
					}
				}
			}
		}
		for _, a := range f.Value.Acceptance {
			g.add(f.Value.ID, a.ID)
		}
	}
	codeLabel := map[string]string{}
	for _, f := range facts {
		v, _ := f.Content.Value.(map[string]any)
		ctx, _ := v["context"].(string)
		switch {
		case f.Kind == "component" && (f.Predicate == "is_package" || f.Predicate == "is_unit") && ctx != "":
			n := "code:" + f.Subject
			codeLabel[n] = fmt.Sprintf("%s（%s）", f.Subject, origin2(f))
			g.add(ctxN(ctx), n)
		case f.Kind == "trace" && f.Predicate == "tested_by":
			file, _ := v["file"].(string)
			n := "test:" + file
			codeLabel[n] = file
			g.add(f.Subject, n)
		case f.Content.Evidence.Origin == fact.OriginVisual:
			file := f.Content.Evidence.Source
			if i := strings.LastIndex(file, ":"); i >= 0 {
				file = file[:i]
			}
			if ctx == "" {
				ctx, _ = v["from_context"].(string)
			}
			if ctx != "" {
				n := "code:" + file
				if _, ok := codeLabel[n]; !ok {
					codeLabel[n] = fmt.Sprintf("%s（目視）", file)
				}
				g.add(ctxN(ctx), n)
			}
		}
	}

	// 起点
	var starts []string
	for _, c := range s.Changes {
		if c.Value.ID == origin {
			starts = append(starts, c.Value.Affects...)
		}
	}
	if len(starts) == 0 {
		starts = []string{origin}
	}
	var nodes []string
	for _, st := range starts {
		switch {
		case g.edges[st] != nil:
			nodes = append(nodes, st)
		case len(names[st]) > 0:
			nodes = append(nodes, names[st]...)
		case g.edges[ctxN(st)] != nil:
			nodes = append(nodes, ctxN(st))
		case strings.Contains(st, ".") && g.edges["el:"+st] != nil:
			nodes = append(nodes, "el:"+st)
		}
	}
	if len(nodes) == 0 {
		return nil, fmt.Errorf("起点 %s が、仕様にも変更要求にもありません", origin)
	}

	// たどる。コンテキストからは、そのコンテキストのコードとテストへだけ進み、ほかの要素へは広げない
	// （コンテキストを経由すると、ほぼすべてに届いてしまい、影響範囲の意味がなくなるため）。
	seen := map[string]bool{}
	queue := append([]string{}, nodes...)
	for _, n := range nodes {
		seen[n] = true
	}
	for len(queue) > 0 {
		n := queue[0]
		queue = queue[1:]
		for m := range g.edges[n] {
			if seen[m] {
				continue
			}
			if strings.HasPrefix(n, "ctx:") && !strings.HasPrefix(m, "code:") {
				continue
			}

			seen[m] = true
			queue = append(queue, m)
		}
	}

	res := &Result{Origin: starts}
	reached := map[string]bool{}
	for n := range seen {
		switch {
		case strings.HasPrefix(n, "code:"):
			res.Code = append(res.Code, codeLabel[n])
		case strings.HasPrefix(n, "test:"):
			res.Tests = append(res.Tests, codeLabel[n])
		case strings.HasPrefix(n, "ctx:"):
			reached[strings.TrimPrefix(n, "ctx:")] = true
		case strings.HasPrefix(n, "el:"):
			res.Spec = append(res.Spec, strings.TrimPrefix(n, "el:"))
		default:
			res.Spec = append(res.Spec, n)
		}
	}
	for c := range reached {
		res.Spec = append(res.Spec, "コンテキスト "+c)
	}
	sort.Strings(res.Spec)
	sort.Strings(res.Code)
	sort.Strings(res.Tests)

	if s.Field != nil {
		for _, o := range s.Field.Value.OutOfField {
			res.Untraceable = append(res.Untraceable, o.Item+"（視野外）")
		}
	}
	for _, u := range unobserved {
		for c := range reached {
			if strings.Contains(u.What, c) {
				res.Untraceable = append(res.Untraceable, u.What+"（"+u.Reason+"）")
				break
			}
		}
	}
	sort.Strings(res.Untraceable)
	res.NonClaims = []string{
		"影響範囲は予測ではなく、今の仕様と観測事実のつながりからたどった結果です",
		"たどれない部分に、影響が無いとは言いません",
	}
	for _, p := range []*[]string{&res.Spec, &res.Code, &res.Tests, &res.Untraceable} {
		if *p == nil {
			*p = []string{}
		}
	}
	return res, nil
}

func origin2(f fact.Fact) string {
	switch f.Content.Evidence.Origin {
	case fact.OriginTelescope:
		return "望遠鏡"
	case fact.OriginVisual:
		return "目視"
	}
	return "仕様"
}
