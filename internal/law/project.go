package law

import (
	"fmt"
	"sort"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// ProjectLaws は、laws.yaml の案件だけの法則を判定する（02 の「法則：laws.yaml」）。
// selected は、走らせる法則の ID（視野の laws の project/… から決まる）。
func ProjectLaws(in Input, selected func(id string) bool) Result {
	var res Result
	if in.Spec.Laws == nil {
		return res
	}
	roles := map[string]string{}
	if in.Spec.ContextMap != nil {
		for _, c := range in.Spec.ContextMap.Value.Contexts {
			roles[c.Name] = c.Role
		}
	}
	for _, l := range in.Spec.Laws.Value.Laws {
		if l.Forbid == nil || !selected(l.ID) {
			continue
		}
		pos := in.Spec.Laws.Path
		if p, ok := in.Spec.IDPos[l.ID]; ok {
			pos = p.String()
		}
		q := l.Question
		if q == "" {
			q = fmt.Sprintf("「%s」に反してよい理由はありますか。あるなら、例外として ADR に残しますか", l.Title)
		}
		var hits []fact.Fact
		for _, f := range in.Facts {
			if f.Kind != l.Forbid.Kind || f.Predicate != l.Forbid.Predicate {
				continue
			}
			if !selects(l.Forbid.Subject, side(f, "from"), roles) {
				continue
			}
			if len(l.Forbid.Object) > 0 && !selects(l.Forbid.Object, side(f, "to"), roles) {
				continue
			}
			hits = append(hits, f)
		}
		sort.SliceStable(hits, func(i, j int) bool { return hits[i].Content.Evidence.Source < hits[j].Content.Evidence.Source })
		for _, f := range hits {
			target := ""
			if t := str(f, "target"); t != "" {
				target = " → " + t
			}
			res.Findings = append(res.Findings, report.Finding{
				Law: l.ID, Gap: report.GapInner, Severity: report.SeverityError,
				Degree: 1, Strength: strengthOf(f),
				Message:  fmt.Sprintf("%s「%s」に反しています：%s%s（%s）", l.ID, l.Title, f.Subject, target, originText(f)),
				Question: q,
				Facts:    []string{f.ID},
				Trace:    []string{f.Content.Evidence.Source, pos},
			})
		}
	}
	return res
}

type place struct{ context, layer string }

// side は、観測事実の主語側（from）か目的語側（to）の、コンテキストと層を返す。
func side(f fact.Fact, which string) place {
	if which == "from" {
		c := str(f, "from_context")
		if c == "" {
			c = str(f, "context")
		}
		l := str(f, "from_layer")
		if l == "" {
			l = str(f, "layer")
		}
		return place{c, l}
	}
	return place{str(f, "to_context"), str(f, "to_layer")}
}

func selects(sel map[string]string, p place, roles map[string]string) bool {
	if p.context == "" {
		return false
	}
	for k, v := range sel {
		switch k {
		case "context":
			if p.context != v {
				return false
			}
		case "role":
			if roles[p.context] != v {
				return false
			}
		case "layer":
			if p.layer != v {
				return false
			}
		default:
			return false // 語彙の誤りは SPEC-SCHEMA が出す
		}
	}
	return true
}

func originText(f fact.Fact) string {
	switch f.Content.Evidence.Origin {
	case fact.OriginSpec:
		return "仕様"
	case fact.OriginTelescope:
		return "コード"
	default:
		return "目視"
	}
}

// PolestarClean は、北極星のファイルに、部品内のずれの指摘が無いかを見る（POLESTAR-CLEAN）。
// 他の法則の結果を読むので、ほかの法則の後に走らせる。
func PolestarClean(s *spec.Spec, findings []report.Finding) []report.Finding {
	if s.Polestars == nil {
		return nil
	}
	var out []report.Finding
	for _, ps := range s.Polestars.Value.Polestars {
		for _, f := range findings {
			if f.Gap != report.GapInner {
				continue
			}
			hit := false
			for _, t := range f.Trace {
				file, _ := splitPos(t)
				if file == ps.Path {
					hit = true
				}
			}
			if !hit {
				continue
			}
			out = append(out, report.Finding{
				Law: "POLESTAR-CLEAN", Gap: report.GapInner, Severity: report.SeverityError,
				Degree: 1, Strength: f.Strength,
				Message:  fmt.Sprintf("北極星（%s）の %s が %s に違反しています：%s", ps.Pattern, ps.Path, f.Law, f.Message),
				Question: "このコードを手本として真似させてよいですか。北極星を直しますか、それとも登録を外しますか",
				Facts:    f.Facts,
				Trace:    append([]string{}, f.Trace...),
			})
		}
	}
	return out
}

func splitPos(t string) (string, string) {
	for i := len(t) - 1; i >= 0; i-- {
		if t[i] == ':' {
			return t[:i], t[i+1:]
		}
	}
	return t, ""
}
