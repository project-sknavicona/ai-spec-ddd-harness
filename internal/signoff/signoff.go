// Package signoff は、審査・承認・警告の受容を扱う（04 の「審査と承認」）。
// 審査（examination）は書いた本人もできる確かめ、承認（approval）は書いた人以外しかできない確かめ。
// どちらも、まとまり（工程ごとに一緒に確かめるファイルの集まり）の、各ファイルのブロブ ID を記録する。
package signoff

import (
	"crypto/sha1"
	"encoding/hex"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"

	"go.yaml.in/yaml/v3"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

const (
	KindExamination = "examination"
	KindApproval    = "approval"
	Format          = "sdh/signoff@1"
)

// Record は、審査・承認の記録（spec/examinations/*.yaml・spec/approvals/*.yaml）。道具だけが書く。
type Record struct {
	Format      string     `yaml:"format"`
	Kind        string     `yaml:"kind"`
	Bundle      string     `yaml:"bundle"`
	By          string     `yaml:"by"`
	At          string     `yaml:"at"`
	ToolVersion string     `yaml:"tool_version"`
	Files       []FileBlob `yaml:"files"`
}

// FileBlob は、ファイルとそのブロブ ID。
type FileBlob struct {
	Path string `yaml:"path"`
	Blob string `yaml:"blob"`
}

// BlobID は、git がファイルの中身から計算する ID と同じ方法で、ブロブ ID を計算する。
// git の実行ファイルが無くても計算でき、git の中の内容と照らし合わせられる。
func BlobID(b []byte) string {
	h := sha1.New()
	fmt.Fprintf(h, "blob %d\x00", len(b))
	h.Write(b)
	return hex.EncodeToString(h.Sum(nil))
}

// Stage は工程のまとまりの種類。
type Stage struct {
	Name     string // field / strategy / model / feature / verify / change
	Kind     string // そのまとまりに要る確かめ方
	Previous string // 前の工程のまとまりの種類（"" なら無し）
}

// Stages は、工程とまとまりの対応（04 の表）。
var Stages = map[string]Stage{
	"field":    {Name: "field", Kind: KindExamination},
	"strategy": {Name: "strategy", Kind: KindExamination, Previous: "field"},
	"model":    {Name: "model", Kind: KindApproval, Previous: "strategy"},
	"feature":  {Name: "feature", Kind: KindApproval, Previous: "model"},
	"verify":   {Name: "verify", Kind: KindApproval, Previous: "feature"},
	"change":   {Name: "change", Kind: KindApproval},
}

// Parse は、まとまりの名前（field・feature:FEAT-0012 など）を、種類と ID に分ける。
func Parse(bundle string) (Stage, string, error) {
	name, id, _ := strings.Cut(bundle, ":")
	st, ok := Stages[name]
	if !ok {
		return Stage{}, "", fmt.Errorf("まとまり %q はありません（field・strategy・model・feature:<ID>・verify:<ID>・change:<ID>）", bundle)
	}
	needID := name == "feature" || name == "verify" || name == "change"
	if needID && id == "" {
		return Stage{}, "", fmt.Errorf("まとまり %s には ID が要ります（例：%s:%s）", name, name, map[string]string{"feature": "FEAT-0012", "verify": "FEAT-0012", "change": "CHG-0003"}[name])
	}
	if !needID && id != "" {
		return Stage{}, "", fmt.Errorf("まとまり %s に ID は付けません", name)
	}
	return st, id, nil
}

// PreviousBundle は、前の工程のまとまりの名前を返す（feature:FEAT-0012 の前は model、verify:FEAT-0012 の前は feature:FEAT-0012）。
func PreviousBundle(bundle string) string {
	st, id, err := Parse(bundle)
	if err != nil || st.Previous == "" {
		return ""
	}
	if st.Previous == "feature" {
		return "feature:" + id
	}
	return st.Previous
}

// RecordPath は、記録のファイルの置き場所。ファイル名に : は使えない OS があるので - に置き換える。
func RecordPath(kind, bundle string) string {
	dir := "spec/approvals"
	if kind == KindExamination {
		dir = "spec/examinations"
	}
	return dir + "/" + strings.ReplaceAll(bundle, ":", "-") + ".yaml"
}

// Files は、まとまりに入るファイル（根からの相対パス、並べ替え済み）を返す。
func Files(s *spec.Spec, bundle string) ([]string, error) {
	st, id, err := Parse(bundle)
	if err != nil {
		return nil, err
	}
	set := map[string]bool{}
	add := func(p string) {
		if p == "" {
			return
		}
		if _, err := os.Stat(filepath.Join(s.Root, filepath.FromSlash(p))); err == nil {
			set[p] = true
		}
	}
	glob := func(pattern string) {
		ms, _ := filepath.Glob(filepath.Join(s.Root, filepath.FromSlash(pattern)))
		for _, m := range ms {
			rel, _ := filepath.Rel(s.Root, m)
			add(filepath.ToSlash(rel))
		}
	}
	fieldFiles := func() { add("spec/field.yaml") }
	strategyFiles := func() {
		glob("spec/strategic/*.yaml")
		glob("spec/flows/*.yaml")
	}
	switch st.Name {
	case "field":
		fieldFiles()
	case "strategy":
		strategyFiles()
	case "model":
		glob("spec/contexts/*/model.yaml")
		add("spec/laws.yaml")
		add("spec/polestars.yaml")
		fieldFiles()
		strategyFiles()
	case "feature", "verify":
		var f *spec.Doc[spec.Feature]
		for _, d := range s.Features {
			if d.Value.ID == id {
				f = d
			}
		}
		if f == nil {
			return nil, fmt.Errorf("機能仕様 %s がありません", id)
		}
		add(f.Path)
		for _, r := range f.Value.Requirements {
			if r.Touches == nil {
				continue
			}
			if r.Touches.Context != "" {
				add("spec/contexts/" + r.Touches.Context + "/model.yaml")
			}
			for _, fl := range r.Touches.Flows {
				add(posFile(s, fl))
			}
			for _, el := range r.Touches.Elements {
				add(posFile(s, el))
			}
		}
	case "change":
		var c *spec.Doc[spec.Change]
		for _, d := range s.Changes {
			if d.Value.ID == id {
				c = d
			}
		}
		if c == nil {
			return nil, fmt.Errorf("変更要求 %s がありません", id)
		}
		add(c.Path)
		for _, a := range c.Value.Affects {
			add(posFile(s, a))
		}
	}
	out := make([]string, 0, len(set))
	for p := range set {
		out = append(out, p)
	}
	sort.Strings(out)
	return out, nil
}

// posFile は、ID か名前で書かれた要素がある仕様のファイルを返す。
func posFile(s *spec.Spec, el string) string {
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

// Snapshot は、まとまりの各ファイルの今のブロブ ID を返す。受容（acceptances.yaml）の、そのまとまりの分も含める。
func Snapshot(s *spec.Spec, bundle string) ([]FileBlob, error) {
	files, err := Files(s, bundle)
	if err != nil {
		return nil, err
	}
	var out []FileBlob
	for _, f := range files {
		b, err := os.ReadFile(filepath.Join(s.Root, filepath.FromSlash(f)))
		if err != nil {
			return nil, err
		}
		out = append(out, FileBlob{Path: f, Blob: BlobID(b)})
	}
	if acc, err := LoadAcceptances(s.Root); err == nil {
		if fb, ok := acceptanceBlob(acc, bundle); ok {
			out = append(out, fb)
		}
	}
	return out, nil
}

// Load は、記録を読む。無ければ nil。
func Load(root, kind, bundle string) (*Record, error) {
	b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(RecordPath(kind, bundle))))
	if os.IsNotExist(err) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	var r Record
	if err := yaml.Unmarshal(b, &r); err != nil {
		return nil, fmt.Errorf("%s を読めません: %v", RecordPath(kind, bundle), err)
	}
	return &r, nil
}

// Save は、記録を書く。
func Save(root string, r *Record) (string, error) {
	rel := RecordPath(r.Kind, r.Bundle)
	abs := filepath.Join(root, filepath.FromSlash(rel))
	if err := os.MkdirAll(filepath.Dir(abs), 0o755); err != nil {
		return "", err
	}
	b, err := yaml.Marshal(r)
	if err != nil {
		return "", err
	}
	return rel, os.WriteFile(abs, b, 0o644)
}

// State は、まとまりの審査・承認の状態。
type State struct {
	Bundle  string
	Kind    string // 要る確かめ方
	Status  string // valid / stale / missing
	Reason  string // stale のときの理由
	Record  *Record
	Changed []string // 記録の後に変わったファイル
}

const (
	Valid   = "valid"
	Stale   = "stale"
	Missing = "missing"
)

// Evaluate は、まとまりの状態を求める。前の工程が有効でなければ、この工程も失効として扱う（04 の「失効」）。
func Evaluate(s *spec.Spec, bundle, toolVersion string) State {
	st, _, err := Parse(bundle)
	if err != nil {
		return State{Bundle: bundle, Status: Missing, Reason: err.Error()}
	}
	out := State{Bundle: bundle, Kind: st.Kind}
	rec, err := Load(s.Root, st.Kind, bundle)
	if err != nil {
		out.Status, out.Reason = Stale, err.Error()
		return out
	}
	if rec == nil {
		out.Status = Missing
		return out
	}
	out.Record = rec
	if s.Harness != nil && s.Harness.Value.MinToolVersion != "" && versionLess(rec.ToolVersion, s.Harness.Value.MinToolVersion) {
		out.Status, out.Reason = Stale, fmt.Sprintf("min_tool_version %s より古い道具（%s）での記録", s.Harness.Value.MinToolVersion, rec.ToolVersion)
		return out
	}
	cur, err := Snapshot(s, bundle)
	if err != nil {
		out.Status, out.Reason = Stale, err.Error()
		return out
	}
	recorded := map[string]string{}
	for _, f := range rec.Files {
		recorded[f.Path] = f.Blob
	}
	now := map[string]bool{}
	for _, f := range cur {
		now[f.Path] = true
		if recorded[f.Path] != f.Blob {
			out.Changed = append(out.Changed, f.Path)
		}
	}
	for p := range recorded {
		if !now[p] {
			out.Changed = append(out.Changed, p)
		}
	}
	sort.Strings(out.Changed)
	if len(out.Changed) > 0 {
		out.Status, out.Reason = Stale, "記録の後に変わったファイルがある："+strings.Join(out.Changed, "・")
		return out
	}
	if prev := PreviousBundle(bundle); prev != "" {
		if ps := Evaluate(s, prev, toolVersion); ps.Status != Valid {
			out.Status, out.Reason = Stale, "前の工程（"+prev+"）の"+kindText(ps.Kind)+"が有効でない"
			return out
		}
	}
	out.Status = Valid
	return out
}

func kindText(k string) string {
	if k == KindExamination {
		return "審査"
	}
	return "承認"
}

// KindText は、確かめ方の日本語の名前。
func KindText(k string) string { return kindText(k) }

func versionLess(a, b string) bool {
	pa, pb := strings.Split(strings.TrimPrefix(a, "v"), "."), strings.Split(strings.TrimPrefix(b, "v"), ".")
	for i := 0; i < 3; i++ {
		var x, y int
		if i < len(pa) {
			fmt.Sscanf(pa[i], "%d", &x)
		}
		if i < len(pb) {
			fmt.Sscanf(pb[i], "%d", &y)
		}
		if x != y {
			return x < y
		}
	}
	return false
}

// AllBundles は、仕様にあるまとまりをすべて返す（工程の順）。
func AllBundles(s *spec.Spec) []string {
	out := []string{"field", "strategy", "model"}
	for _, f := range s.Features {
		out = append(out, "feature:"+f.Value.ID, "verify:"+f.Value.ID)
	}
	for _, c := range s.Changes {
		out = append(out, "change:"+c.Value.ID)
	}
	return out
}

// Stem は、記録のファイル名から、まとまりの名前を戻す（feature-FEAT-0012 → feature:FEAT-0012）。
func Stem(file string) string {
	base := strings.TrimSuffix(path.Base(file), ".yaml")
	if name, id, ok := strings.Cut(base, "-"); ok {
		if _, known := Stages[name]; known {
			return name + ":" + id
		}
	}
	return base
}
