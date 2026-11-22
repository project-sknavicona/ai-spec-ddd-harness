package flow

// Hop は、道の 1 つのコンテキストでの計算。
type Hop struct {
	Context string
	Calc    Calc
	// Raw が true なら、端数処理前の明細から計算し直す（変換の source: raw、または道の起点）。
	// false なら、上流で丸めた合計を受け取って、さらに自分の規約を当てる（source: upstream）。
	Raw bool
}

// Chain は、変換をつないだ道。最初の値から最後の値を求める関数になる。
type Chain struct {
	Hops []Hop
}

// Run は、明細の金額から、道の各コンテキストでの値を求める。
func (c Chain) Run(lines []Amount) []Amount {
	vals := make([]Amount, len(c.Hops))
	for i, h := range c.Hops {
		if i == 0 || h.Raw {
			vals[i] = h.Calc.Apply(lines)
			continue
		}
		// 上流の合計は 1 つの値なので、丸める時点に関係なく、合計に規約を当てる。
		vals[i] = Round(vals[i-1], h.Calc.Scale, h.Calc.Rounding)
	}
	return vals
}

// Scales は、道に出てくる桁の一覧。
func (c Chain) Scales() []int {
	seen := map[int]bool{}
	var out []int
	for _, h := range c.Hops {
		if !seen[h.Calc.Scale] {
			seen[h.Calc.Scale] = true
			out = append(out, h.Calc.Scale)
		}
	}
	return out
}

// Outcome は、反例の探索の結果。
type Outcome struct {
	Tried     int
	MaxDev    Amount   // 見つかったずれの最大値
	Counter   []Amount // 最初に見つかった反例の入力（無ければ nil）
	CounterAt [][]Amount
}

// Search は、入力の組を順に試し、dev（ずれ）が tolerance を超える入力を探す。
// dev は、各道の値の列を受け取り、ずれを返す。最初に見つかった反例と、ずれの最大値を返す。
func Search(chains []Chain, inputs [][]Amount, tolerance Amount, dev func(vals [][]Amount) Amount) Outcome {
	var o Outcome
	for _, lines := range inputs {
		vals := make([][]Amount, len(chains))
		for i, c := range chains {
			vals[i] = c.Run(lines)
		}
		d := dev(vals)
		o.Tried++
		if d > tolerance {
			if d > o.MaxDev {
				o.MaxDev = d
			}
			if o.Counter == nil {
				o.Counter = lines
				o.CounterAt = vals
			}
		}
	}
	return o
}

// Abs は絶対値。
func Abs(a Amount) Amount {
	if a < 0 {
		return -a
	}
	return a
}
