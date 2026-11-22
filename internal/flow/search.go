package flow

import (
	"fmt"
	"sort"
)

// Range は、反例の探索で試す入力の範囲（03 の FLOW-THROUGH の手順 3）。
type Range struct {
	Seed     uint64
	MinLines int
	MaxLines int
	MinValue Amount
	MaxValue Amount
	Trials   int
}

// DefaultRange は既定の範囲（06 の Q6）。
var DefaultRange = Range{
	Seed:     42,
	MinLines: 1,
	MaxLines: 20,
	MinValue: FromCents(1),         // 0.01
	MaxValue: FromCents(100000000), // 1,000,000
	Trials:   10000,
}

// Describe は、仮定として出すための範囲の説明。
func (r Range) Describe() string {
	return fmt.Sprintf("種 %d・明細 %d〜%d 件・%s〜%s・%d 通り", r.Seed, r.MinLines, r.MaxLines, group(r.MinValue), group(r.MaxValue), r.Trials)
}

// group は、整数部を 3 桁ごとにカンマで区切る。
func group(a Amount) string {
	s := a.String()
	intPart, frac := s, ""
	for i := 0; i < len(s); i++ {
		if s[i] == '.' {
			intPart, frac = s[:i], s[i:]
			break
		}
	}
	var out []byte
	for i := range intPart {
		if i > 0 && (len(intPart)-i)%3 == 0 {
			out = append(out, ',')
		}
		out = append(out, intPart[i])
	}
	return string(out) + frac
}

// BoundaryInputs は、端数の境目を含む入力の組を返す。scales は、計算に出てくる桁の一覧。
// 端数のずれは境目で起きるので、乱数より先に必ず試す。明細の件数が少ない順に並べる（小さい反例を先に見つけるため）。
func BoundaryInputs(scales []int) [][]Amount {
	base := Amount(100) * one
	set := map[Amount]bool{}
	for _, s := range scales {
		u := Amount(1)
		for i := 0; i < Precision-s; i++ {
			u *= 10
		}
		if u == 1 {
			continue // 小数第 4 位で丸める規約には、表せる境目が無い
		}
		half := u / 2
		for _, v := range []Amount{base + half, base + half - Epsilon, base + half + Epsilon, base + Epsilon, base + u - Epsilon} {
			set[v] = true
		}
	}
	vals := make([]Amount, 0, len(set))
	for v := range set {
		vals = append(vals, v)
	}
	sort.Slice(vals, func(i, j int) bool { return vals[i] < vals[j] })

	var out [][]Amount
	var rec func(prefix []Amount, start, n int)
	rec = func(prefix []Amount, start, n int) {
		if len(prefix) == n {
			out = append(out, append([]Amount(nil), prefix...))
			return
		}
		for i := start; i < len(vals); i++ { // 重複を許す組み合わせ（順番違いは同じ合計になるので省く）
			rec(append(prefix, vals[i]), i, n)
		}
	}
	for n := 1; n <= 3; n++ {
		rec(nil, 0, n)
	}
	return out
}

// RandomInputs は、決まった種から入力の組を作る。値は 0.01 単位。
func RandomInputs(r Range) [][]Amount {
	g := splitmix64{state: r.Seed}
	minC, maxC := int64(r.MinValue/100), int64(r.MaxValue/100)
	if maxC < minC {
		maxC = minC
	}
	out := make([][]Amount, 0, r.Trials)
	for t := 0; t < r.Trials; t++ {
		n := r.MinLines + int(g.next()%uint64(r.MaxLines-r.MinLines+1))
		lines := make([]Amount, n)
		for i := range lines {
			lines[i] = FromCents(minC + int64(g.next()%uint64(maxC-minC+1)))
		}
		out = append(out, lines)
	}
	return out
}

// splitmix64 は、決まった種から決まった列を作る乱数。
// 標準ライブラリの乱数は版によって列が変わり得るので、30 年同じ結果を保つために、手順を固定したものを持つ。
type splitmix64 struct{ state uint64 }

func (s *splitmix64) next() uint64 {
	s.state += 0x9e3779b97f4a7c15
	z := s.state
	z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9
	z = (z ^ (z >> 27)) * 0x94d049bb133111eb
	return z ^ (z >> 31)
}
