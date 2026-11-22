// Package fact は観測事実の型と、仕様から観測事実を作る処理を持つ（03 の「観測事実」）。
package fact

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"sort"
)

// 出どころ。
const (
	OriginSpec      = "spec"
	OriginTelescope = "telescope"
	OriginVisual    = "visual"
)

// Fact は観測事実。5 つの項目（種類・軸・主語・述語・内容）を持つ。
type Fact struct {
	ID        string  `json:"id"`
	Kind      string  `json:"kind"`
	Axis      string  `json:"axis"`
	Subject   string  `json:"subject"`
	Predicate string  `json:"predicate"`
	Content   Content `json:"content"`
}

// Content は値と証拠。
type Content struct {
	Value    any      `json:"value"`
	Evidence Evidence `json:"evidence"`
}

// Evidence は証拠。必須。
type Evidence struct {
	Origin   string `json:"origin"`
	Source   string `json:"source"`
	Digest   string `json:"digest,omitempty"`
	Observer string `json:"observer"`
}

// New は観測事実を作り、ID を計算する。
// ID は、出どころ・種類・軸・主語・述語・値から計算する。証拠の位置は含めないので、行が動いても ID は変わらない。
func New(kind, axis, subject, predicate string, value any, ev Evidence) Fact {
	f := Fact{Kind: kind, Axis: axis, Subject: subject, Predicate: predicate, Content: Content{Value: value, Evidence: ev}}
	f.ID = computeID(f)
	return f
}

func computeID(f Fact) string {
	// encoding/json は map のキーを並べ替えて出すので、同じ値なら同じバイト列になる。
	b, _ := json.Marshal([]any{f.Content.Evidence.Origin, f.Kind, f.Axis, f.Subject, f.Predicate, f.Content.Value})
	sum := sha256.Sum256(b)
	return "F-" + hex.EncodeToString(sum[:8])
}

// Sort は、観測事実を決まった順に並べる（同じ入力なら同じ出力にするため）。
func Sort(fs []Fact) {
	sort.SliceStable(fs, func(i, j int) bool {
		a, b := fs[i], fs[j]
		if a.Kind != b.Kind {
			return a.Kind < b.Kind
		}
		if a.Subject != b.Subject {
			return a.Subject < b.Subject
		}
		if a.Predicate != b.Predicate {
			return a.Predicate < b.Predicate
		}
		return a.ID < b.ID
	})
}
