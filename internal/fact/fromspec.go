package fact

import (
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// FromSpec は、仕様から観測事実（出どころ：仕様）を作る。
func FromSpec(s *spec.Spec, observer string) []Fact {
	b := &builder{s: s, observer: observer}
	b.contextMap()
	b.models()
	b.flows()
	b.features()
	Sort(b.out)
	return b.out
}

type builder struct {
	s        *spec.Spec
	observer string
	out      []Fact
}

func (b *builder) add(kind, axis, subject, predicate string, value any, pos spec.Pos) {
	b.out = append(b.out, New(kind, axis, subject, predicate, value, Evidence{
		Origin:   OriginSpec,
		Source:   pos.String(),
		Observer: b.observer,
	}))
}

func (b *builder) idPos(id, file string) spec.Pos {
	if p, ok := b.s.IDPos[id]; ok {
		return p
	}
	return spec.Pos{File: file}
}

func (b *builder) namePos(kind, name, file string) spec.Pos {
	if p, ok := b.s.NamePos[kind+":"+name+"@"+file]; ok {
		return p
	}
	if p, ok := b.s.NamePos[kind+":"+name]; ok {
		return p
	}
	return spec.Pos{File: file}
}

func (b *builder) contextMap() {
	cm := b.s.ContextMap
	if cm == nil {
		return
	}
	for _, c := range cm.Value.Contexts {
		v := map[string]any{"status": c.Status}
		if c.Role != "" {
			v["role"] = c.Role
		}
		if len(c.Layers) > 0 {
			v["layers"] = c.Layers
		}
		v["context"] = c.Name
		b.add("component", "context", c.Name, "is_context", v, b.namePos("context", c.Name, cm.Path))
	}
	for _, r := range cm.Value.Relations {
		p := b.idPos(r.ID, cm.Path)
		b.add("relation", "context", r.Downstream, "depends_on", map[string]any{
			"target": r.Upstream, "relation": r.ID, "pattern": r.Pattern, "carries": r.Carries,
			"from_context": r.Downstream, "to_context": r.Upstream,
		}, p)
		for _, t := range r.Translations {
			b.add("translation", "value", t.ID, "translates", map[string]any{
				"relation": r.ID, "value": t.Value, "source": t.Source, "from": t.From, "to": t.To,
			}, b.idPos(t.ID, cm.Path))
		}
	}
}

func (b *builder) models() {
	for _, m := range b.s.Models {
		ctx := m.Value.Context
		for _, vo := range m.Value.ValueObjects {
			if len(vo.Convention) > 0 {
				b.add("convention", "value", ctx+"."+vo.Name, "has_convention", vo.Convention, b.namePos("value_object", vo.Name, m.Path))
			}
		}
		for _, a := range m.Value.Aggregates {
			subj := ctx + "." + a.Name
			ap := b.namePos("aggregate", a.Name, m.Path)
			b.add("component", "model", subj, "is_aggregate", map[string]any{"root": a.Root, "context": ctx}, ap)
			if len(a.States) > 0 {
				b.add("state", "model", subj, "has_states", a.States, ap)
			}
			for _, inv := range a.Invariants {
				b.add("contract", "model", subj, "has_invariant", map[string]any{"id": inv.ID, "statement": inv.Statement, "context": ctx}, b.idPos(inv.ID, m.Path))
			}
			for _, c := range a.Commands {
				b.add("capability", "model", subj, "has_command", map[string]any{"name": c.Name, "emits": c.Emits, "context": ctx}, ap)
			}
		}
		for _, e := range m.Value.Events {
			b.add("capability", "contract", ctx+"."+e.Name, "is_event", map[string]any{"version": e.Version, "published": e.Published, "context": ctx, "fields": fieldList(e.Fields)}, b.namePos("event", e.Name, m.Path))
		}
		for _, p := range m.Value.Policies {
			v := map[string]any{"id": p.ID, "name": p.Name, "context": ctx}
			if p.Order != nil {
				v["before"] = p.Order.Before
				v["after"] = p.Order.After
			}
			b.add("contract", "model", ctx+"."+p.Name, "is_policy", v, b.idPos(p.ID, m.Path))
		}
	}
}

func (b *builder) flows() {
	for _, f := range b.s.Flows {
		steps := make([]map[string]string, 0, len(f.Value.Steps))
		for _, st := range f.Value.Steps {
			steps = append(steps, map[string]string{"context": st.Context, "via": st.Via})
		}
		p := b.idPos(f.Value.ID, f.Path)
		b.add("runtime", "flow", f.Value.ID, "carries_through", map[string]any{"value": f.Value.Carries, "steps": steps}, p)
		for _, e := range f.Value.EndToEnd {
			b.add("contract", "flow", f.Value.ID, "promises", map[string]any{"id": e.ID, "tolerance": e.Tolerance}, b.idPos(e.ID, f.Path))
		}
	}
}

func (b *builder) features() {
	for _, f := range b.s.Features {
		for _, a := range f.Value.Acceptance {
			b.add("trace", "spec", a.ID, "accepts", map[string]any{"requirement": a.Requirement, "feature": f.Value.ID}, b.idPos(a.ID, f.Path))
		}
	}
}

func fieldList(fs []spec.EventField) []string {
	out := make([]string, 0, len(fs))
	for _, f := range fs {
		out = append(out, f.Name+":"+f.Type)
	}
	return out
}
