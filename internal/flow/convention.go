package flow

import (
	"sort"
	"strconv"
	"strings"
)

// 丸める時点（閉じた語彙）。
const (
	PerLine  = "per_line"  // 明細ごとに丸めてから合計する
	PerTotal = "per_total" // 合計してから丸める
)

// 計算の段が読む規約のキー。これ以外のキー（暦・時刻の帯など）は照合の段だけが読む。
const (
	KeyUnit      = "unit"
	KeyScale     = "scale"
	KeyRounding  = "rounding"
	KeyAppliedAt = "applied_at"
)

// Calc は、計算できる形にした規約。
type Calc struct {
	Unit      string
	Scale     int
	Rounding  string
	AppliedAt string
}

// ToCalc は、規約を計算できる形にする。計算できなければ、その理由を返す。
// 初版で計算できるのは金額の端数処理（端数処理の種類・丸める時点・桁）だけ（06 の Q4）。
func ToCalc(conv map[string]string) (Calc, string) {
	c := Calc{Unit: conv[KeyUnit], Rounding: conv[KeyRounding], AppliedAt: conv[KeyAppliedAt]}
	if c.Rounding == "" {
		return c, "端数処理（rounding）が書かれていない"
	}
	if !contains(RoundingModes, c.Rounding) {
		return c, "端数処理 " + strconv.Quote(c.Rounding) + " は計算できない"
	}
	if c.AppliedAt == "" {
		c.AppliedAt = PerTotal
	} else if c.AppliedAt != PerLine && c.AppliedAt != PerTotal {
		return c, "丸める時点 " + strconv.Quote(c.AppliedAt) + " は計算できない"
	}
	if s, ok := conv[KeyScale]; ok && s != "" {
		n, err := strconv.Atoi(s)
		if err != nil || n < 0 || n > Precision {
			return c, "桁 " + strconv.Quote(s) + " は計算できない（0〜" + strconv.Itoa(Precision) + "）"
		}
		c.Scale = n
	}
	return c, ""
}

// Apply は、明細の金額に規約を当てて、合計を求める。
func (c Calc) Apply(lines []Amount) Amount {
	var sum Amount
	if c.AppliedAt == PerLine {
		for _, l := range lines {
			sum += Round(l, c.Scale, c.Rounding)
		}
		return sum
	}
	for _, l := range lines {
		sum += l
	}
	return Round(sum, c.Scale, c.Rounding)
}

// Merge は、base に over を重ねた規約を返す（変換の to に無いキーは、下流のモデルの規約から補う）。
func Merge(base, over map[string]string) map[string]string {
	out := map[string]string{}
	for k, v := range base {
		out[k] = v
	}
	for k, v := range over {
		out[k] = v
	}
	return out
}

// Diff は、2 つの規約で値が違うキーを、並べて返す。片方にしか無いキーは比べない。
func Diff(a, b map[string]string) []string {
	var keys []string
	for k, av := range a {
		if bv, ok := b[k]; ok && norm(av) != norm(bv) {
			keys = append(keys, k)
		}
	}
	sort.Strings(keys)
	return keys
}

func norm(s string) string { return strings.TrimSpace(s) }

func contains(xs []string, x string) bool {
	for _, s := range xs {
		if s == x {
			return true
		}
	}
	return false
}
