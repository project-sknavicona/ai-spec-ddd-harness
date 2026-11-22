package law

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"go.yaml.in/yaml/v3"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/signoff"
	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// ---- SPEC-LIVE-CHANGE ----

type specLiveChange struct{}

func (specLiveChange) ID() string { return "SPEC-LIVE-CHANGE" }

type element struct {
	live  bool
	canon string
	pos   string
	names []string // 変更要求の affects で、この要素を指せる書き方
}

func canon(v any) string {
	b, _ := json.Marshal(v)
	return string(b)
}

// elements は、仕様の要素を、稼働中かどうかと、中身を比べるための文字列にする。
func elements(s *spec.Spec) map[string]element {
	out := map[string]element{}
	pos := func(id string, fallback string) string {
		if p, ok := s.IDPos[id]; ok {
			return p.String()
		}
		return fallback
	}
	liveCtx := map[string]bool{}
	if cm := s.ContextMap; cm != nil {
		for _, c := range cm.Value.Contexts {
			liveCtx[c.Name] = c.Status == "live"
			p := cm.Path
			if np, ok := s.NamePos["context:"+c.Name]; ok {
				p = np.String()
			}
			out["context:"+c.Name] = element{live: c.Status == "live", canon: canon(c), pos: p, names: []string{c.Name}}
		}
		for _, r := range cm.Value.Relations {
			live := r.Status == "live" || (r.Status == "" && liveCtx[r.Upstream] && liveCtx[r.Downstream])
			body := r
			body.Translations = nil
			out[r.ID] = element{live: live, canon: canon(body), pos: pos(r.ID, cm.Path), names: []string{r.ID}}
			for _, t := range r.Translations {
				out[t.ID] = element{live: live, canon: canon(t), pos: pos(t.ID, cm.Path), names: []string{t.ID, r.ID}}
			}
		}
	}
	for _, m := range s.Models {
		ctx := m.Value.Context
		live := liveCtx[ctx]
		for _, vo := range m.Value.ValueObjects {
			out["value_object:"+ctx+"."+vo.Name] = element{live: live, canon: canon(vo), pos: m.Path, names: []string{vo.Name, ctx + "." + vo.Name}}
		}
		for _, a := range m.Value.Aggregates {
			body := a
			body.Invariants = nil
			out["aggregate:"+ctx+"."+a.Name] = element{live: live, canon: canon(body), pos: m.Path, names: []string{a.Name, ctx + "." + a.Name}}
			for _, inv := range a.Invariants {
				out[inv.ID] = element{live: live, canon: canon(inv), pos: pos(inv.ID, m.Path), names: []string{inv.ID, a.Name}}
			}
		}
		for _, e := range m.Value.Events {
			out["event:"+ctx+"."+e.Name] = element{live: live, canon: canon(e), pos: m.Path, names: []string{e.Name, ctx + "." + e.Name}}
		}
		for _, p := range m.Value.Policies {
			out[p.ID] = element{live: live, canon: canon(p), pos: pos(p.ID, m.Path), names: []string{p.ID, p.Name}}
		}
	}
	for _, f := range s.Flows {
		out[f.Value.ID] = element{live: f.Value.Status == "live", canon: canon(f.Value), pos: pos(f.Value.ID, f.Path), names: []string{f.Value.ID}}
	}
	for _, f := range s.Features {
		out[f.Value.ID] = element{live: f.Value.Status == "live", canon: canon(f.Value), pos: pos(f.Value.ID, f.Path), names: []string{f.Value.ID}}
	}
	return out
}

// Check は、基点で稼働中（live）だった要素が、変更要求なしに変わっていないかを見る。
// 変更要求（spec/changes/CHG-*.yaml）の affects に、その要素（ID か名前）が書かれていれば、変えてよい。
func (specLiveChange) Check(in Input) Result {
	var res Result
	if in.Base == nil {
		res.Unobserved = append(res.Unobserved, report.Unobserved{
			What:   "稼働中の仕様の変更（SPEC-LIVE-CHANGE）",
			Reason: "比べる基点が無い（sdh check --base <基点> で確かめる）",
		})
		return res
	}
	allowed := map[string]bool{}
	for _, c := range in.Spec.Changes {
		for _, a := range c.Value.Affects {
			allowed[a] = true
		}
	}
	before, after := elements(in.Base), elements(in.Spec)
	keys := make([]string, 0, len(before))
	for k := range before {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		b := before[k]
		if !b.live {
			continue
		}
		a, exists := after[k]
		if exists && a.canon == b.canon {
			continue
		}
		ok := false
		for _, n := range b.names {
			if allowed[n] {
				ok = true
			}
		}
		if ok {
			continue
		}
		what := "変わっています"
		where := b.pos
		if !exists {
			what = "消えています"
		} else {
			where = a.pos
		}
		label := k
		if i := strings.Index(k, ":"); i >= 0 {
			label = k[i+1:]
		}
		res.Findings = append(res.Findings, report.Finding{
			Law: "SPEC-LIVE-CHANGE", Gap: report.GapSpec, Severity: report.SeverityError,
			Degree: 1, Strength: report.StrengthVerified,
			Message:  fmt.Sprintf("稼働中の %s が、変更要求なしに%s", label, what),
			Question: "この変更は、どの観測記録か課題から来ていますか。変更要求（spec/changes/CHG-*.yaml）の affects に書きますか",
			Trace:    []string{where},
		})
	}
	return res
}

// ---- SPEC-BLUR ----

type specBlur struct{}

func (specBlur) ID() string { return "SPEC-BLUR" }

var orderWords = []string{"前に", "後に", "してから", "より先", "の後", "before", "after"}

// Check は、要求がピンぼけ（どこに触れるかがぼやけていて、実装の幅が広く開いている）でないかを見る（02 の「ピンぼけ」）。警告。
func (specBlur) Check(in Input) Result {
	var res Result
	s := in.Spec
	policyOrder := map[string]bool{}
	for _, m := range s.Models {
		for _, p := range m.Value.Policies {
			if p.Order != nil && (len(p.Order.Before) > 0 || len(p.Order.After) > 0) {
				policyOrder[p.ID] = true
				policyOrder[p.Name] = true
			}
		}
	}
	for _, f := range s.Features {
		for _, r := range f.Value.Requirements {
			p := f.Path
			if pos, ok := s.IDPos[r.ID]; ok {
				p = pos.String()
			}
			add := func(msg, q string) {
				res.Findings = append(res.Findings, report.Finding{
					Law: "SPEC-BLUR", Gap: report.GapSpec, Severity: report.SeverityWarning,
					Degree: 1, Strength: report.StrengthVerified,
					Message: fmt.Sprintf("%s：%s", r.ID, msg), Question: q, Trace: []string{p},
				})
			}
			t := r.Touches
			if t == nil || (len(t.Elements) == 0 && len(t.Flows) == 0) {
				add("どの集約・方針・流れに触れるかが書かれていません（touches が無いか、コンテキストだけ）",
					"この要求は、どのコンテキストの、どの集約か方針に触れますか。どの順で処理しますか")
				continue
			}
			for _, el := range t.Elements {
				if _, isVO := s.NamePos["value_object:"+el]; isVO && len(t.Flows) == 0 {
					add(fmt.Sprintf("値オブジェクト %s に触れるのに、その値が通る流れが書かれていません", el),
						fmt.Sprintf("%s は、どの流れで、どのコンテキストへ運ばれますか", el))
				}
			}
			hasOrderWord := false
			for _, w := range orderWords {
				if strings.Contains(r.EARS, w) {
					hasOrderWord = true
				}
			}
			if hasOrderWord {
				refers := false
				for _, el := range t.Elements {
					if policyOrder[el] {
						refers = true
					}
				}
				if !refers {
					add("処理の順序に関わる言葉があるのに、順序（order）を持つ方針を参照していません",
						"その順序は、どの方針で決まっていますか。方針に order として書きますか")
				}
			}
		}
	}
	return res
}

// ---- DETAIL-REF・DETAIL-STALE ----

type detailFront struct {
	Format      string `yaml:"format"`
	DerivesFrom []struct {
		ID   string `yaml:"id"`
		Blob string `yaml:"blob"`
	} `yaml:"derives_from"`
}

// DetailDir は、AI の領域の置き場所。
const DetailDir = "spec/detail"

// detailFiles は、AI の領域のファイルを読んで、先頭の YAML（--- で囲んだ部分）を返す。
func detailFiles(root string) ([]string, map[string]*detailFront, map[string]string) {
	ms, _ := filepath.Glob(filepath.Join(root, filepath.FromSlash(DetailDir), "*.md"))
	sort.Strings(ms)
	var files []string
	fronts := map[string]*detailFront{}
	errs := map[string]string{}
	for _, m := range ms {
		rel, _ := filepath.Rel(root, m)
		rel = filepath.ToSlash(rel)
		files = append(files, rel)
		b, err := os.ReadFile(m)
		if err != nil {
			errs[rel] = "読めない"
			continue
		}
		b = bytes.ReplaceAll(b, []byte("\r\n"), []byte("\n"))
		if !bytes.HasPrefix(b, []byte("---\n")) {
			errs[rel] = "先頭に --- で囲んだ YAML（derives_from）が無い"
			continue
		}
		end := bytes.Index(b[4:], []byte("\n---"))
		if end < 0 {
			errs[rel] = "先頭の YAML が --- で閉じていない"
			continue
		}
		var fm detailFront
		if err := yaml.Unmarshal(b[4:4+end], &fm); err != nil {
			errs[rel] = "先頭の YAML を読めない：" + err.Error()
			continue
		}
		if fm.Format != "sdh/detail@1" {
			errs[rel] = "format は sdh/detail@1 でなければならない"
			continue
		}
		if len(fm.DerivesFrom) == 0 {
			errs[rel] = "derives_from が無い（どの決定から導いたかが分からない詳細は置かない）"
			continue
		}
		fronts[rel] = &fm
	}
	return files, fronts, errs
}

type detailLaw struct{ id string }

func (l detailLaw) ID() string { return l.id }

// Check は、AI の領域（spec/detail/）の詳細が、人の領域の実在する要素を指しているか（DETAIL-REF）、
// その要素のファイルが詳細を書いた後に変わっていないか（DETAIL-STALE）を見る（01 の P7、02）。
// 意味の上で食い違っていないかは見ない（AI レビュアーとテストが見る）。
func (l detailLaw) Check(in Input) Result {
	var res Result
	files, fronts, errs := detailFiles(in.Spec.Root)
	for _, f := range files {
		if e, bad := errs[f]; bad {
			if l.id == "DETAIL-REF" {
				res.Findings = append(res.Findings, report.Finding{
					Law: "DETAIL-REF", Gap: report.GapSpec, Severity: report.SeverityError, Degree: 1, Strength: report.StrengthVerified,
					Message: "AI の領域の詳細の形が違います：" + e, Question: "この詳細は、どの決定（人の領域の要素）から導いたものですか",
					Trace: []string{f},
				})
			}
			continue
		}
		for _, d := range fronts[f].DerivesFrom {
			file := posFileOf(in.Spec, d.ID)
			if file == "" {
				if l.id == "DETAIL-REF" {
					res.Findings = append(res.Findings, report.Finding{
						Law: "DETAIL-REF", Gap: report.GapSpec, Severity: report.SeverityError, Degree: 1, Strength: report.StrengthVerified,
						Message:  fmt.Sprintf("AI の領域の詳細が、人の領域に無い要素 %s を指しています", d.ID),
						Question: fmt.Sprintf("%s は消えたか、名前が変わりましたか。詳細の derives_from を直しますか", d.ID),
						Trace:    []string{f},
					})
				}
				continue
			}
			if l.id != "DETAIL-STALE" {
				continue
			}
			b, err := os.ReadFile(filepath.Join(in.Spec.Root, filepath.FromSlash(file)))
			if err != nil || signoff.BlobID(b) == d.Blob {
				continue
			}
			res.Findings = append(res.Findings, report.Finding{
				Law: "DETAIL-STALE", Gap: report.GapSpec, Severity: report.SeverityWarning, Degree: 1, Strength: report.StrengthVerified,
				Message:  fmt.Sprintf("AI の領域の詳細が古くなっています（%s のある %s が、詳細を書いた後に変わった）", d.ID, file),
				Question: "詳細を、今の決定に合わせて書き直しますか",
				Trace:    []string{f, file},
			})
		}
	}
	return res
}

func posFileOf(s *spec.Spec, el string) string {
	if p, ok := s.IDPos[el]; ok {
		return p.File
	}
	for _, k := range []string{"aggregate", "value_object", "event", "command", "context"} {
		if p, ok := s.NamePos[k+":"+el]; ok {
			return p.File
		}
	}
	return ""
}

// ---- CONTRACT-VERSION ----

type contractVersion struct{}

func (contractVersion) ID() string { return "CONTRACT-VERSION" }

// Check は、基点と比べて、公開するイベントの中身（fields）が変わったのに版（version）が上がっていないかを見る。
// コードの中のイベントの形との照合は行わない（仕様の中の宣言どうしを比べる）。
func (contractVersion) Check(in Input) Result {
	var res Result
	if in.Base == nil {
		res.Unobserved = append(res.Unobserved, report.Unobserved{
			What:   "公開の契約の版（CONTRACT-VERSION）",
			Reason: "比べる基点が無い（sdh check --base <基点> で確かめる）",
		})
		return res
	}
	type ev struct {
		e   spec.Event
		pos string
	}
	collect := func(s *spec.Spec) map[string]ev {
		out := map[string]ev{}
		for _, m := range s.Models {
			for _, e := range m.Value.Events {
				p := m.Path
				if np, ok := s.NamePos["event:"+e.Name]; ok && np.File == m.Path {
					p = np.String()
				}
				out[m.Value.Context+"."+e.Name] = ev{e, p}
			}
		}
		return out
	}
	before, after := collect(in.Base), collect(in.Spec)
	keys := make([]string, 0, len(before))
	for k := range before {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		b, a := before[k], after[k]
		if !b.e.Published || a.e.Name == "" || !a.e.Published {
			continue // 消えた・公開をやめたイベントは、稼働中なら SPEC-LIVE-CHANGE が見る
		}
		changed := canon(fieldsOf(b.e)) != canon(fieldsOf(a.e))
		switch {
		case a.e.Version < b.e.Version:
			res.Findings = append(res.Findings, report.Finding{
				Law: "CONTRACT-VERSION", Gap: report.GapSpec, Severity: report.SeverityError, Degree: 1, Strength: report.StrengthVerified,
				Message:  fmt.Sprintf("公開するイベント %s の版が %d から %d に下がっています", k, b.e.Version, a.e.Version),
				Question: "版を下げた理由は何ですか。受け取る側は、同じ版で中身が違うものを受け取ることになりませんか",
				Trace:    []string{a.pos},
			})
		case changed && a.e.Version == b.e.Version:
			res.Findings = append(res.Findings, report.Finding{
				Law: "CONTRACT-VERSION", Gap: report.GapSpec, Severity: report.SeverityError, Degree: 1, Strength: report.StrengthVerified,
				Message:  fmt.Sprintf("公開するイベント %s の中身（fields）が変わったのに、版が %d のままです", k, a.e.Version),
				Question: "版を上げますか。受け取る側が古い版のまま受け取れるよう、古い版も残しますか",
				Trace:    []string{a.pos},
			})
		}
	}
	return res
}

func fieldsOf(e spec.Event) []string {
	out := make([]string, 0, len(e.Fields))
	for _, f := range e.Fields {
		out = append(out, f.Name+":"+f.Type)
	}
	sort.Strings(out)
	return out
}
