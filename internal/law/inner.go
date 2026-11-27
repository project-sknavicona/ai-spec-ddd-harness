package law

import (
	"fmt"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
)

// 部品内のずれの法則（03）。望遠鏡の観測事実（コード）と、仕様の観測事実を並べて判定する。

func val(f fact.Fact) map[string]any {
	if m, ok := f.Content.Value.(map[string]any); ok {
		return m
	}
	return map[string]any{}
}

func str(f fact.Fact, key string) string {
	s, _ := val(f)[key].(string)
	return s
}

func strengthOf(fs ...fact.Fact) string {
	for _, f := range fs {
		if f.Content.Evidence.Origin == fact.OriginVisual {
			return report.StrengthVisual
		}
	}
	return report.StrengthVerified
}

// ---- LAYER-DIRECTION ----

type layerDirection struct{}

func (layerDirection) ID() string { return "LAYER-DIRECTION" }

func (layerDirection) Check(in Input) Result {
	var res Result
	for _, f := range in.Facts {
		if f.Kind != "relation" || f.Predicate != "depends_on" || f.Content.Evidence.Origin == fact.OriginSpec {
			continue
		}
		from, to := str(f, "from_layer"), str(f, "to_layer")
		if from != "domain" || to == "" || to == "domain" {
			continue
		}
		res.Findings = append(res.Findings, report.Finding{
			Law: "LAYER-DIRECTION", Gap: report.GapInner, Severity: report.SeverityError,
			Degree: 1, Strength: strengthOf(f),
			Message:  fmt.Sprintf("ドメイン層の %s が、%s 層の %s に依存しています", f.Subject, to, str(f, "target")),
			Question: "ドメイン層がこの部品に頼る理由は何ですか。必要な操作をドメイン層のインターフェースとして置き、実装を外の層に移せますか",
			Facts:    []string{f.ID},
			Trace:    []string{f.Content.Evidence.Source},
		})
	}
	return res
}

// ---- CONTEXT-BOUNDARY ----

type contextBoundary struct{}

func (contextBoundary) ID() string { return "CONTEXT-BOUNDARY" }

func (contextBoundary) Check(in Input) Result {
	var res Result
	declared := map[string]bool{} // "下流→上流"
	if in.Spec.ContextMap != nil {
		for _, r := range in.Spec.ContextMap.Value.Relations {
			declared[r.Downstream+"→"+r.Upstream] = true
		}
	}
	for _, f := range in.Facts {
		if f.Kind != "relation" || f.Predicate != "depends_on" || f.Content.Evidence.Origin == fact.OriginSpec {
			continue
		}
		from, to := str(f, "from_context"), str(f, "to_context")
		if from == "" || to == "" || from == to || declared[from+"→"+to] {
			continue
		}
		res.Findings = append(res.Findings, report.Finding{
			Law: "CONTEXT-BOUNDARY", Gap: report.GapInner, Severity: report.SeverityError,
			Degree: 1, Strength: strengthOf(f),
			Message:  fmt.Sprintf("%s（%s）が %s（%s）に依存していますが、%s から %s への関係が宣言されていません", f.Subject, from, str(f, "target"), to, from, to),
			Question: fmt.Sprintf("%s が %s を必要とする理由は何ですか。関係として宣言しますか、それとも既にある関係を通して受け取れますか", from, to),
			Facts:    []string{f.ID},
			Trace:    []string{f.Content.Evidence.Source},
		})
	}
	return res
}

// ---- MODEL-CODE-NAME ----

type modelCodeName struct{}

func (modelCodeName) ID() string { return "MODEL-CODE-NAME" }

func (modelCodeName) Check(in Input) Result {
	var res Result
	codeCtx := map[string]bool{}  // コードがあるコンテキスト
	typedCtx := map[string]bool{} // 型のある言語のコードがあるコンテキスト
	types := map[string]bool{}    // "ctx:名前"
	var programs []fact.Fact
	for _, f := range in.Facts {
		if f.Content.Evidence.Origin == fact.OriginSpec || f.Kind != "component" {
			continue
		}
		ctx := str(f, "context")
		switch f.Predicate {
		case "is_package", "is_unit":
			codeCtx[ctx] = true
			if str(f, "lang") != "netcobol" {
				typedCtx[ctx] = true
			}
		case "declares_type":
			types[ctx+":"+str(f, "name")] = true
		case "declares_program":
			programs = append(programs, f)
		}
	}
	var rules []spec.NamingRule
	if in.Spec.Field != nil && in.Spec.Field.Value.Code != nil {
		rules = in.Spec.Field.Value.Code.Names
	}
	// byRule は、命名の決まり（field.yaml の code.names）で、型の無い言語のプログラムに当たるものがあるかを見る。
	byRule := func(ctx, kind, name string) (matched, hasRule bool) {
		for _, r := range rules {
			target := r.Aggregate
			if kind == "値オブジェクト" {
				target = r.ValueObject
			}
			if target != name || r.Program == "" {
				continue
			}
			hasRule = true
			for _, p := range programs {
				if str(p, "context") == ctx && str(p, "lang") == r.Lang && telescope.Match(strings.ToUpper(r.Program), strings.ToUpper(str(p, "name"))) {
					return true, true
				}
			}
		}
		return false, hasRule
	}
	for _, m := range in.Spec.Models {
		ctx := m.Value.Context
		type elem struct{ kind, name, nameKey string }
		var elems []elem
		for _, a := range m.Value.Aggregates {
			elems = append(elems, elem{"集約", a.Name, "aggregate:" + a.Name})
		}
		for _, vo := range m.Value.ValueObjects {
			elems = append(elems, elem{"値オブジェクト", vo.Name, "value_object:" + vo.Name})
		}
		if len(elems) == 0 {
			continue
		}
		if !codeCtx[ctx] {
			res.Unobserved = append(res.Unobserved, report.Unobserved{
				What:   ctx + " の集約・値オブジェクトとコードの名前の照らし合わせ（MODEL-CODE-NAME）",
				Reason: ctx + " のコードを望遠鏡で読めていない（視野に無い、または読み方が未実装）",
			})
			continue
		}
		for _, e := range elems {
			if types[ctx+":"+e.name] {
				continue
			}
			matched, hasRule := byRule(ctx, e.kind, e.name)
			if matched {
				continue
			}
			if !typedCtx[ctx] && !hasRule {
				res.Unobserved = append(res.Unobserved, report.Unobserved{
					What:   fmt.Sprintf("%s の%s %s とコードの名前の照らし合わせ（MODEL-CODE-NAME）", ctx, e.kind, e.name),
					Reason: "型の無い言語（NetCOBOL）の命名の決まりが field.yaml の code.names に無い",
				})
				continue
			}
			p := m.Path
			if pos, ok := in.Spec.NamePos[e.nameKey+"@"+m.Path]; ok {
				p = pos.String()
			}
			res.Findings = append(res.Findings, report.Finding{
				Law: "MODEL-CODE-NAME", Gap: report.GapInner, Severity: report.SeverityError,
				Degree: 1, Strength: report.StrengthVerified,
				Message:  fmt.Sprintf("%s %s に当たる型（またはプログラム）が、%s のコードにありません", e.kind, e.name, ctx),
				Question: fmt.Sprintf("%s はコードで別の名前になっていますか。仕様とコードのどちらの名前に揃えますか", e.name),
				Trace:    []string{p},
			})
		}
	}
	return res
}

// ---- AC-TEST ----

type acTest struct{}

func (acTest) ID() string { return "AC-TEST" }

// Check は、受入基準ごとに、その ID を持つテストがあるかを見る。
// 重さは機能仕様の状態で変える：本番で動いている（status: live）ならエラー、機能仕様の承認が有効（実装前・実装中）なら警告、
// それ以外（書く途中）は見ない。承認済みかどうかは、審査・承認の記録から決める。
// 例外（手順書だけのテスト）は認めない（03）。
func (acTest) Check(in Input) Result {
	var res Result
	if !in.TestsRead {
		if len(in.Spec.Features) > 0 {
			res.Unobserved = append(res.Unobserved, report.Unobserved{
				What:   "受入基準とテストの結び付き（AC-TEST）",
				Reason: "テストを読む望遠鏡が視野に無い（この版で読めるのは Go のテスト）",
			})
		}
		return res
	}
	tested := map[string][]fact.Fact{}
	for _, f := range in.Facts {
		if f.Kind == "trace" && f.Predicate == "tested_by" {
			tested[f.Subject] = append(tested[f.Subject], f)
		}
	}
	approved := map[string]bool{}
	for _, st := range in.Signoffs {
		if st.Status == signoff.Valid && strings.HasPrefix(st.Bundle, "feature:") {
			approved[strings.TrimPrefix(st.Bundle, "feature:")] = true
		}
	}
	known := map[string]bool{}
	missing := 0
	for _, ft := range in.Spec.Features {
		for _, a := range ft.Value.Acceptance {
			known[a.ID] = true
			if len(tested[a.ID]) > 0 {
				continue
			}
			sev, state := "", ""
			switch {
			case ft.Value.Status == "live":
				sev, state = report.SeverityError, "本番で動いている"
			case approved[ft.Value.ID]:
				sev, state = report.SeverityWarning, "承認済み"
			default:
				continue
			}
			missing++
			p := ft.Path
			if pos, ok := in.Spec.IDPos[a.ID]; ok {
				p = pos.String()
			}
			res.Findings = append(res.Findings, report.Finding{
				Law: "AC-TEST", Gap: report.GapInner, Severity: sev,
				Degree: 1, Strength: report.StrengthVerified,
				Message:  fmt.Sprintf("受入基準 %s を確かめるテストがありません（%s は%s）", a.ID, ft.Value.ID, state),
				Question: fmt.Sprintf("%s を自動のテストで確かめられますか。確かめられないなら、確かめられる形に受入基準を書き直せますか", a.ID),
				Trace:    []string{p},
			})
		}
	}
	// テストから ID を 1 つも読めていないときは、原因（テストが視野の外にある、ID を書いていない）を示す。
	if missing > 0 && len(tested) == 0 {
		res.Findings = append(res.Findings, report.Finding{
			Law: "AC-TEST", Gap: report.GapInner, Severity: report.SeverityWarning,
			Degree: float64(missing), Strength: report.StrengthVerified,
			Message:  "テストから受入基準の ID を 1 つも読めていません。テストのファイルが視野（code.include）の外にあるか、除かれている（code.exclude）か、テストに ID を書いていません",
			Question: "テストのファイルを視野に入れますか。テストに受入基準の ID を書きますか",
			Trace:    []string{"spec/field.yaml"},
		})
	}
	var orphans []string
	for id := range tested {
		if !known[id] {
			orphans = append(orphans, id)
		}
	}
	sort.Strings(orphans)
	for _, id := range orphans {
		f := tested[id][0]
		res.Findings = append(res.Findings, report.Finding{
			Law: "AC-TEST", Gap: report.GapInner, Severity: report.SeverityWarning,
			Degree: 1, Strength: strengthOf(f),
			Message:  fmt.Sprintf("テスト %s が、仕様に無い受入基準 %s を指しています", str(f, "test"), id),
			Question: fmt.Sprintf("%s は消えたか、番号が変わりましたか。テストの ID を直しますか", id),
			Facts:    []string{f.ID},
			Trace:    []string{f.Content.Evidence.Source},
		})
	}
	return res
}
