// Package law は法則を持つ。法則は観測事実（と仕様）を読んで指摘を返すだけで、観測事実を作らない（03 の「法則」）。
package law

import (
	"fmt"
	"sort"
	"strconv"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/visual"
)

// Input は法則に渡すもの。
type Input struct {
	Spec     *spec.Spec
	Base     *spec.Spec // 基点の仕様（sdh check --base のときだけ）
	Facts    []fact.Fact
	Problems []spec.Problem // 読み込みと形の検査で見つかった問題
	// TestsRead は、テストを読む望遠鏡が走ったか。走っていなければ、受入基準とテストの結び付きは未観測。
	TestsRead bool
	// Visual は、目視のファイルの各行を確かめた結果。
	Visual []visual.Entry
	// Signoffs は、まとまりごとの審査・承認の状態。
	Signoffs []signoff.State
}

// Law は 1 本の法則。
type Law interface {
	ID() string
	Check(in Input) Result
}

// Result は、法則の判定の結果。指摘に加えて、判定できなかった範囲（未観測）と、判定の前提（仮定）を返す。
type Result struct {
	Findings    []report.Finding
	Unobserved  []report.Unobserved
	Assumptions []string
}

// Builtin は、組み込みの法則の ID の一覧（03 の「組み込みの法則（初版）」）。
var Builtin = []string{
	"SPEC-SCHEMA", "SPEC-ID", "SPEC-RATIONALE", "SPEC-LIVE-CHANGE", "SPEC-BLUR",
	"LAYER-DIRECTION", "CONTEXT-BOUNDARY", "MODEL-CODE-NAME", "AC-TEST", "CONTRACT-VERSION",
	"FLOW-PAIR", "FLOW-THROUGH", "FLOW-UNTRANSLATED",
	"ROUTE-CONSISTENT", "ROUTE-DECL",
	"POLESTAR-CLEAN", "VISUAL-STALE", "DETAIL-REF", "DETAIL-STALE",
	"SIGNOFF-STALE",
}

// Implemented は、この版の道具で実装済みの法則。
func Implemented() []Law {
	return []Law{
		problemLaw{id: "SPEC-SCHEMA", question: "形式（02）どおりに直せますか。形式に無い書き方が要るなら、形式の版を上げる提案をしますか"},
		problemLaw{id: "SPEC-ID", question: "参照先の名前か ID を変えましたか。重複しているなら、どちらが正しい要素ですか"},
		problemLaw{id: "SPEC-RATIONALE", question: "なぜそう決めたのですか。理由が分からなくなると、30 年後に誰も変えられなくなります"},
		flowPair{}, flowUntranslated{}, routeDecl{},
		flowThrough{}, routeConsistent{},
		layerDirection{}, contextBoundary{}, modelCodeName{}, acTest{},
		visualStale{}, signoffStale{},
		specLiveChange{}, specBlur{}, contractVersion{}, detailLaw{id: "DETAIL-REF"}, detailLaw{id: "DETAIL-STALE"},
	}
}

// problemLaw は、読み込みと形の検査の問題を指摘に変える法則（仕様の形の法則）。
type problemLaw struct {
	id       string
	question string
}

func (l problemLaw) ID() string { return l.id }

func (l problemLaw) Check(in Input) Result {
	var out []report.Finding
	for _, p := range in.Problems {
		if p.Law != l.id {
			continue
		}
		out = append(out, report.Finding{
			Law:      l.id,
			Gap:      report.GapSpec,
			Severity: report.SeverityError,
			Degree:   1,
			Strength: report.StrengthVerified,
			Message:  p.Message,
			Question: l.question,
			Trace:    []string{spec.Pos{File: p.File, Line: p.Line}.String()},
		})
	}
	return Result{Findings: out}
}

// visualStale は、目視のファイルを確かめる（VISUAL-STALE）。
// 形や出典の誤りはエラー。指紋が今のソースと違う（古い）目視は、判定に使わず、未観測として出す（安全とも違反とも扱わない）。
type visualStale struct{}

func (visualStale) ID() string { return "VISUAL-STALE" }

func (visualStale) Check(in Input) Result {
	var res Result
	staleBy := map[string]int{}
	var order []string
	for _, e := range in.Visual {
		switch e.Status {
		case visual.StatusInvalid:
			res.Findings = append(res.Findings, report.Finding{
				Law: "VISUAL-STALE", Gap: report.GapVisual, Severity: report.SeverityError,
				Degree: 1, Strength: report.StrengthVerified,
				Message:  "目視の形か出典が違います：" + e.Reason,
				Question: "この目視を書き直しますか。出典のファイルが消えたなら、目視も消しますか",
				Trace:    []string{e.File + ":" + strconv.Itoa(e.Line)},
			})
		case visual.StatusStale:
			if staleBy[e.Source] == 0 {
				order = append(order, e.Source)
			}
			staleBy[e.Source]++
		}
	}
	sort.Strings(order)
	for _, src := range order {
		res.Unobserved = append(res.Unobserved, report.Unobserved{
			What:   fmt.Sprintf("%s の目視（%d 件）", src, staleBy[src]),
			Reason: "目視が古い（目視の後に出典のファイルが変わった）。sdh visual plan で、目視をやり直す部分が分かる",
		})
	}
	return res
}

// signoffStale は、記録のある審査・承認が失効していないかを見る（SIGNOFF-STALE）。
// 失効は警告にする。次の工程に進めるかどうかは、skill とフックが状態を見て止める。
type signoffStale struct{}

func (signoffStale) ID() string { return "SIGNOFF-STALE" }

func (signoffStale) Check(in Input) Result {
	var res Result
	for _, st := range in.Signoffs {
		if st.Status != signoff.Stale || st.Record == nil {
			continue
		}
		res.Findings = append(res.Findings, report.Finding{
			Law: "SIGNOFF-STALE", Gap: report.GapSpec, Severity: report.SeverityWarning,
			Degree: float64(len(st.Changed)), Strength: report.StrengthVerified,
			Message:  fmt.Sprintf("まとまり %s の%sが失効しています（%s）", st.Bundle, signoff.KindText(st.Kind), st.Reason),
			Question: fmt.Sprintf("変わった内容を確かめ直しますか（sdh %s %s）", map[string]string{signoff.KindExamination: "examine", signoff.KindApproval: "approve"}[st.Kind], st.Bundle),
			Trace:    []string{signoff.RecordPath(st.Kind, st.Bundle)},
		})
	}
	return res
}
