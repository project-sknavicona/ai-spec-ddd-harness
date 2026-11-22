// Package report は判定の結果の形と、その出し方を持つ（03 の「報告」）。
package report

import (
	"encoding/json"
	"fmt"
	"io"
	"sort"
	"strings"
)

const (
	VerdictPass     = "pass"
	VerdictBoundary = "pass_with_boundary"
	VerdictFail     = "fail"

	SeverityError   = "error"
	SeverityWarning = "warning"

	StrengthVerified = "verified"
	StrengthAssumed  = "assumed"
	StrengthVisual   = "visual"

	GapSpec   = "spec"
	GapInner  = "inner-gap"
	GapPath   = "path-gap"
	GapRoute  = "route-gap"
	GapVisual = "visual" // 目視のファイルの誤り
)

// Result は判定の結果。
type Result struct {
	Verdict     string       `json:"verdict"`
	Field       FieldInfo    `json:"field"`
	Findings    []Finding    `json:"findings"`
	Unobserved  []Unobserved `json:"unobserved"`
	Assumptions []string     `json:"assumptions"`
	NonClaims   []string     `json:"non_claims"`
	// Comparison は、基点と比べたとき（sdh check --base）だけ付く。
	Comparison *Comparison `json:"comparison,omitempty"`
}

// Comparison は、基点の結果との比較。
type Comparison struct {
	Base         string         `json:"base"`
	Resolved     []Finding      `json:"resolved"`
	New          []Finding      `json:"new"`
	Continued    []Finding      `json:"continued"`
	Interference []Interference `json:"interference"`
}

// Interference は、干渉の候補：ある違反が解消し、同時に別の法則の違反が生じ、両者が同じ観測事実を根拠に含むもの。
type Interference struct {
	Resolved    string   `json:"resolved"`
	New         string   `json:"new"`
	SharedFacts []string `json:"shared_facts"`
}

// FieldInfo は視野の情報。
type FieldInfo struct {
	Examined bool     `json:"examined"`
	Approved bool     `json:"approved"`
	Digest   string   `json:"digest"`
	Contexts []string `json:"contexts"`
}

// Finding は指摘。
type Finding struct {
	Law            string   `json:"law"`
	Gap            string   `json:"gap"`
	Severity       string   `json:"severity"`
	Degree         float64  `json:"degree"`
	Strength       string   `json:"strength"`
	Message        string   `json:"message"`
	Question       string   `json:"question"`
	Counterexample any      `json:"counterexample,omitempty"`
	Facts          []string `json:"facts"`
	Trace          []string `json:"trace"`
	// Accepted は、警告を理由付きで受け容れたもの（sdh accept）。受容した警告は結果から消さず、受容済みとして出し続ける。
	Accepted bool `json:"accepted,omitempty"`
}

// Unobserved は未観測の範囲。
type Unobserved struct {
	What   string `json:"what"`
	Reason string `json:"reason"`
}

// Finalize は、並べ替えと合否の計算を行う。nil の配列は空の配列にする（JSON で null を出さないため）。
func (r *Result) Finalize() {
	if r.Findings == nil {
		r.Findings = []Finding{}
	}
	if r.Unobserved == nil {
		r.Unobserved = []Unobserved{}
	}
	if r.Assumptions == nil {
		r.Assumptions = []string{}
	}
	if r.NonClaims == nil {
		r.NonClaims = []string{}
	}
	if r.Field.Contexts == nil {
		r.Field.Contexts = []string{}
	}
	for i := range r.Findings {
		if r.Findings[i].Facts == nil {
			r.Findings[i].Facts = []string{}
		}
		if r.Findings[i].Trace == nil {
			r.Findings[i].Trace = []string{}
		}
	}
	r.Assumptions = uniqueStrings(r.Assumptions)
	r.Unobserved = uniqueUnobserved(r.Unobserved)
	sort.SliceStable(r.Findings, func(i, j int) bool {
		a, b := r.Findings[i], r.Findings[j]
		if a.Severity != b.Severity {
			return a.Severity == SeverityError
		}
		if a.Law != b.Law {
			return a.Law < b.Law
		}
		at, bt := strings.Join(a.Trace, ","), strings.Join(b.Trace, ",")
		if at != bt {
			return lessTrace(at, bt)
		}
		return a.Message < b.Message
	})
	r.Verdict = verdict(r)
}

func uniqueStrings(xs []string) []string {
	seen := map[string]bool{}
	out := xs[:0:0]
	for _, x := range xs {
		if !seen[x] {
			seen[x] = true
			out = append(out, x)
		}
	}
	return out
}

func uniqueUnobserved(xs []Unobserved) []Unobserved {
	seen := map[Unobserved]bool{}
	out := xs[:0:0]
	for _, x := range xs {
		if !seen[x] {
			seen[x] = true
			out = append(out, x)
		}
	}
	return out
}

// lessTrace は "file:line" を、ファイル名、行の数値の順で比べる。
func lessTrace(a, b string) bool {
	af, al := splitTrace(a)
	bf, bl := splitTrace(b)
	if af != bf {
		return af < bf
	}
	return al < bl
}

func splitTrace(t string) (string, int) {
	if i := strings.LastIndex(t, ":"); i >= 0 {
		var n int
		if _, err := fmt.Sscanf(t[i+1:], "%d", &n); err == nil {
			return t[:i], n
		}
	}
	return t, 0
}

// Recompute は、指摘を入れ替えた後に、合否を計算し直す。
func (r *Result) Recompute() { r.Verdict = verdict(r) }

// verdict は 03 の「合否の決め方」に従う。
// 仮定がある（反例が見つからなかったのは試した範囲だけ、など）ときも、合格とは言わない。
func verdict(r *Result) string {
	boundary := len(r.Unobserved) > 0 || len(r.Assumptions) > 0
	for _, f := range r.Findings {
		if f.Severity == SeverityError {
			return VerdictFail
		}
		if f.Strength == StrengthAssumed || f.Strength == StrengthVisual {
			boundary = true
		}
	}
	if boundary {
		return VerdictBoundary
	}
	return VerdictPass
}

// WriteJSON は JSON で出す（AI が読む）。
func WriteJSON(w io.Writer, r *Result) error {
	enc := json.NewEncoder(w)
	enc.SetIndent("", "  ")
	enc.SetEscapeHTML(false)
	return enc.Encode(r)
}

// WriteText は人が読む形で出す。01 の P7 に従い、人が決めることだけを出す：
// エラーと警告は問いと一緒に出し、未観測・仮定は件数だけを出す。詳細は JSON か sdh explain で引く。
func WriteText(w io.Writer, r *Result) error {
	var b strings.Builder
	fmt.Fprintf(&b, "結果: %s\n", verdictText(r.Verdict))
	for _, f := range r.Findings {
		loc := ""
		if len(f.Trace) > 0 {
			loc = f.Trace[0] + "  "
		}
		fmt.Fprintf(&b, "\n[%s] %s %s%s\n", findingLabel(f), f.Law, loc, f.Message)
		if f.Question != "" && !f.Accepted {
			fmt.Fprintf(&b, "  問い: %s\n", f.Question)
		}
	}
	if c := r.Comparison; c != nil {
		fmt.Fprintf(&b, "\n基点 %s と比べて：解消 %d 件、新規 %d 件、継続 %d 件\n", c.Base, len(c.Resolved), len(c.New), len(c.Continued))
		for _, x := range c.Interference {
			fmt.Fprintf(&b, "  干渉の候補：「%s」が解消し、「%s」が生じた（同じ観測事実 %s）\n", x.Resolved, x.New, strings.Join(x.SharedFacts, "・"))
		}
	}
	if len(r.Unobserved) > 0 || len(r.Assumptions) > 0 {
		fmt.Fprintf(&b, "\n未観測 %d 件、仮定 %d 件（中身は --format json で見られます）\n", len(r.Unobserved), len(r.Assumptions))
	}
	_, err := io.WriteString(w, b.String())
	return err
}

func verdictText(v string) string {
	switch v {
	case VerdictPass:
		return "合格（pass）"
	case VerdictBoundary:
		return "条件付きの合格（pass_with_boundary）"
	default:
		return "不合格（fail）"
	}
}

func severityText(s string) string {
	if s == SeverityError {
		return "エラー"
	}
	return "警告"
}

func findingLabel(f Finding) string {
	if f.Accepted {
		return "警告・受容済み"
	}
	return severityText(f.Severity)
}
