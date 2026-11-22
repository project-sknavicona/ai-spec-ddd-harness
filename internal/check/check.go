// Package check は、観測 → 判定 → 報告 の順に検査を行う（sdh check の中身）。
package check

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"path/filepath"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/fact"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/law"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/golang"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/java"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/netcobol"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/python"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/typescript"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/visual"
)

// NonClaims は、どの結果にも付ける「主張しないこと」（03）。
var NonClaims = []string{
	"振る舞いが正しいこと",
	"テストの中身が受入基準と合っていること",
	"目視に漏れが無いこと",
	"AI の領域が人の領域と意味の上で食い違っていないこと",
}

// alwaysOn は、視野の laws に関係なく必ず走らせる法則。仕様の形が崩れていると、ほかの判定の前提が成り立たず、審査・承認の失効は視野で外せないため。
var alwaysOn = map[string]bool{"SPEC-SCHEMA": true, "SPEC-ID": true, "SPEC-RATIONALE": true, "SIGNOFF-STALE": true}

// Observe は、観測事実を集める（判定はしない）。
func Observe(root, toolVersion string) ([]fact.Fact, []spec.Problem, error) {
	s, problems, err := spec.Load(root)
	if err != nil {
		return nil, nil, err
	}
	problems = append(problems, spec.Validate(s, toolVersion)...)
	facts := append(fact.FromSpec(s, "sdh-spec@"+toolVersion), observeCode(s, toolVersion).facts...)
	fact.Sort(facts)
	return facts, problems, nil
}

// Run は検査を行う。
func Run(root, toolVersion string) (*report.Result, error) {
	return RunWith(root, toolVersion, nil)
}

// RunBase は、基点（git の ref）と今の両方で検査し、比較を付ける。newOnly なら、新たに生じた指摘だけを結果に残す。
func RunBase(root, ref, toolVersion string, newOnly bool) (*report.Result, error) {
	dir, cleanup, err := Snapshot(root, ref)
	if err != nil {
		return nil, err
	}
	defer cleanup()
	var base *report.Result
	var baseSpec *spec.Spec
	if bs, _, err := spec.Load(dir); err == nil {
		baseSpec = bs
		base, _ = RunWith(dir, toolVersion, nil)
	}
	cur, err := RunWith(root, toolVersion, baseSpec)
	if err != nil {
		return nil, err
	}
	if base == nil {
		base = &report.Result{}
	}
	c := Compare(base, cur)
	c.Base = ref
	cur.Comparison = c
	if newOnly {
		cur.Findings = c.New
		cur.Recompute()
	}
	return cur, nil
}

// RunWith は、基点の仕様（無ければ nil）を渡して検査を行う。基点の仕様は、稼働中の仕様の変更（SPEC-LIVE-CHANGE）を見るのに使う。
func RunWith(root, toolVersion string, baseSpec *spec.Spec) (*report.Result, error) {
	s, problems, err := spec.Load(root)
	if err != nil {
		return nil, err
	}
	problems = append(problems, spec.Validate(s, toolVersion)...)
	facts := fact.FromSpec(s, "sdh-spec@"+toolVersion)

	r := &report.Result{NonClaims: append([]string{}, NonClaims...)}
	code := observeCode(s, toolVersion)
	facts = append(facts, code.facts...)
	fact.Sort(facts)
	r.Unobserved = append(r.Unobserved, code.unobserved...)

	selected := selectLaws(s)
	var states []signoff.State
	for _, b := range signoff.AllBundles(s) {
		states = append(states, signoff.Evaluate(s, b, toolVersion))
	}
	in := law.Input{Spec: s, Base: baseSpec, Facts: facts, Problems: problems, TestsRead: code.testsRead, Visual: code.visual, Signoffs: states}
	implemented := map[string]bool{}
	for _, l := range law.Implemented() {
		implemented[l.ID()] = true
		if selected[l.ID()] || alwaysOn[l.ID()] {
			res := l.Check(in)
			r.Findings = append(r.Findings, res.Findings...)
			r.Unobserved = append(r.Unobserved, res.Unobserved...)
			r.Assumptions = append(r.Assumptions, res.Assumptions...)
		}
	}

	pres := law.ProjectLaws(in, func(id string) bool { return selected["project/"+id] || selected["project/*"] })
	r.Findings = append(r.Findings, pres.Findings...)
	r.Unobserved = append(r.Unobserved, pres.Unobserved...)
	if selected["POLESTAR-CLEAN"] {
		implemented["POLESTAR-CLEAN"] = true
		r.Findings = append(r.Findings, law.PolestarClean(s, r.Findings)...)
	}

	var missing []string
	for _, id := range law.Builtin {
		if selected[id] && !implemented[id] {
			missing = append(missing, id)
		}
	}
	if len(missing) > 0 {
		r.Unobserved = append(r.Unobserved, report.Unobserved{
			What:   "法則 " + strings.Join(missing, "・"),
			Reason: fmt.Sprintf("この版の sdh（%s）では未実装", toolVersion),
		})
	}

	fieldInfo(s, r, states)
	markAccepted(s, r)
	for _, u := range s.Unchecked {
		r.Unobserved = append(r.Unobserved, report.Unobserved{What: u, Reason: "形を定めていないので、形を検査していない"})
	}
	r.Finalize()
	return r, nil
}

// selectLaws は、視野の laws（builtin/* ・project/* ・法則の ID）から、走らせる法則を決める。
func selectLaws(s *spec.Spec) map[string]bool {
	out := map[string]bool{}
	if s.Field == nil {
		return out
	}
	for _, pat := range s.Field.Value.Laws {
		switch {
		case pat == "builtin/*":
			for _, id := range law.Builtin {
				out[id] = true
			}
		case pat == "project/*":
			out["project/*"] = true
		case strings.HasPrefix(pat, "builtin/"):
			out[strings.TrimPrefix(pat, "builtin/")] = true
		case strings.HasPrefix(pat, "project/"):
			out[pat] = true
		default:
			for _, id := range law.Builtin {
				if ok, _ := filepath.Match(pat, id); ok {
					out[id] = true
				}
			}
		}
	}
	return out
}

func fieldInfo(s *spec.Spec, r *report.Result, states []signoff.State) {
	if s.Field == nil {
		return
	}
	sum := sha256.Sum256(s.Field.Bytes)
	r.Field.Digest = "sha256:" + hex.EncodeToString(sum[:])
	r.Field.Contexts = append([]string{}, s.Field.Value.Contexts...)
	sort.Strings(r.Field.Contexts)

	for _, st := range states {
		switch st.Bundle {
		case "field":
			r.Field.Examined = st.Status == signoff.Valid
		case "model": // 視野は、戦術設計の承認で確かめ直される（04）
			r.Field.Approved = st.Status == signoff.Valid
		}
	}
	for _, o := range s.Field.Value.OutOfField {
		r.NonClaims = append(r.NonClaims, "視野外："+o.Item+"（"+o.Reason+"）")
	}
}

// observers は、言語ごとの望遠鏡。
var observers = map[string]func(*telescope.Scope, spec.Reader, string) ([]fact.Fact, []telescope.Unread){
	"go": func(sc *telescope.Scope, _ spec.Reader, v string) ([]fact.Fact, []telescope.Unread) {
		return golang.Observe(sc, v)
	},
	"java":       java.Observe,
	"typescript": typescript.Observe,
	"python":     python.Observe,
	"netcobol":   netcobol.Observe,
}

type codeResult struct {
	facts      []fact.Fact
	unobserved []report.Unobserved
	testsRead  bool
	visual     []visual.Entry
}

// observeCode は、視野の読み方（readers）に従ってコードを望遠鏡で読み、AI の目視を読み込む。
// 読めない言語・読み方は、未観測として出す。
func observeCode(s *spec.Spec, toolVersion string) codeResult {
	var out codeResult
	out.visual = visual.Load(s.Root)
	var sc *telescope.Scope
	if s.Field != nil && s.Field.Value.Code != nil {
		sc = telescope.NewScope(s.Root, s.Field.Value.Code)
	} else {
		sc = telescope.NewScope(s.Root, nil)
	}
	for _, e := range out.visual {
		if e.Status == visual.StatusOK {
			out.facts = append(out.facts, enrich(sc, e))
		}
	}
	if s.Field == nil || s.Field.Value.Code == nil || len(s.Field.Value.Code.Include) == 0 {
		return out
	}
	code := s.Field.Value.Code
	if len(code.Readers) == 0 && len(sc.Files) > 0 {
		out.unobserved = append(out.unobserved, report.Unobserved{
			What: "コード（" + strings.Join(code.Include, "・") + "）", Reason: "読み方（field.yaml の code.readers）が決まっていない",
		})
		return out
	}
	for _, rd := range code.Readers {
		switch {
		case rd.By == "telescope" && observers[rd.Lang] != nil:
			fs, unread := observers[rd.Lang](sc, rd, toolVersion)
			out.facts = append(out.facts, fs...)
			if rd.Lang != "netcobol" { // NetCOBOL のテストは Go で書く（03）
				out.testsRead = true
			}
			for _, u := range unread {
				out.unobserved = append(out.unobserved, report.Unobserved{What: u.What, Reason: u.Reason})
			}
		case rd.By == "telescope":
			out.unobserved = append(out.unobserved, report.Unobserved{
				What: rd.Lang + " のコード", Reason: fmt.Sprintf("%s の望遠鏡は、この版の sdh（%s）では未実装", rd.Lang, toolVersion),
			})
		}
	}
	for _, it := range visual.Plan(sc, visualLangs(code), out.visual) {
		if it.Reason == "no_visual" {
			out.unobserved = append(out.unobserved, report.Unobserved{
				What: it.File, Reason: "目視が無い（読み方が目視の言語）。sdh visual plan で、目視をする部分が分かる",
			})
		}
	}
	return out
}

func visualLangs(code *spec.FieldCode) map[string][]string {
	out := map[string][]string{}
	for _, rd := range code.Readers {
		if rd.By == "visual" {
			for _, x := range rd.Extensions {
				out[rd.Lang] = append(out[rd.Lang], strings.ToLower(x))
			}
		}
	}
	return out
}

// enrich は、目視の観測事実に、道具が決める項目（出典の場所が属するコンテキストと層）を足す。
// コンテキストと層は field.yaml の対応から決まるので、AI に書かせない。
func enrich(sc *telescope.Scope, e visual.Entry) fact.Fact {
	f := e.Fact
	m, ok := f.Content.Value.(map[string]any)
	if !ok {
		return f
	}
	v := map[string]any{}
	for k, x := range m {
		v[k] = x
	}
	if p, ok := sc.PlaceOf(e.Source); ok {
		if f.Kind == "relation" {
			v["from_context"], v["from_layer"] = p.Context, p.Layer
		} else {
			v["context"], v["layer"] = p.Context, p.Layer
		}
	}
	if t, ok := v["target"].(string); ok && f.Kind == "relation" {
		if p, ok := sc.PlaceOf(t); ok {
			v["to_context"], v["to_layer"] = p.Context, p.Layer
		}
	}
	return fact.New(f.Kind, f.Axis, f.Subject, f.Predicate, v, f.Content.Evidence)
}

// VisualPlan は、目視が要る部分を返す（sdh visual plan）。
func VisualPlan(root string) ([]visual.PlanItem, error) {
	s, _, err := spec.Load(root)
	if err != nil {
		return nil, err
	}
	var code *spec.FieldCode
	if s.Field != nil {
		code = s.Field.Value.Code
	}
	sc := telescope.NewScope(root, code)
	langs := map[string][]string{}
	if code != nil {
		langs = visualLangs(code)
	}
	return visual.Plan(sc, langs, visual.Load(root)), nil
}

// markAccepted は、受け容れた警告に印を付ける。エラーは受け容れられない。
func markAccepted(s *spec.Spec, r *report.Result) {
	acc, err := signoff.LoadAcceptances(s.Root)
	if err != nil {
		r.Unobserved = append(r.Unobserved, report.Unobserved{What: signoff.AcceptancesPath, Reason: err.Error()})
		return
	}
	keys := map[string]bool{}
	for _, a := range acc.Acceptances {
		keys[signoff.Key(a.Law, a.Trace, a.Message)] = true
	}
	for i, f := range r.Findings {
		if f.Severity != report.SeverityWarning || len(f.Trace) == 0 {
			continue
		}
		if keys[signoff.Key(f.Law, f.Trace[0], f.Message)] {
			r.Findings[i].Accepted = true
		}
	}
}
