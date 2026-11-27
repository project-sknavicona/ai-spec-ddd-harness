// Package order は注文のコンテキスト。クーポンの割引と税込み額の計算を持つ。
package order

// Money は円（整数、小数なし）。注文では、明細ごとに 1 回だけ四捨五入する。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// DiscountPercent はクーポンの割引率（整数のパーセント。クーポンが無ければ 0）。
// 0〜100 が前提（INV-0001）。範囲外の値の扱いは今回の対象外で、検査はしない。
type DiscountPercent int

// Order は注文の集約。
type Order struct {
	Lines           []Line
	DiscountPercent DiscountPercent
}

// taxPercent は税率（10%、1 種類）。
const taxPercent = 10

// LineAmount は明細の税込み額。
// 単価×数量×(100−割引率)×(100+税率) / 10000 を、途中で丸めず、1 回だけ四捨五入する。
// 小数の誤差を避けるため、整数のまま計算する。
func LineAmount(l Line, discountPercent DiscountPercent) Money {
	num := l.Price * l.Qty * (100 - int(discountPercent)) * (100 + taxPercent)
	return Money((num + 5000) / 10000)
}

// Total は注文の税込み額。明細ごとに四捨五入した税込み額の合計。
func (o Order) Total() Money {
	var sum Money
	for _, l := range o.Lines {
		sum += LineAmount(l, o.DiscountPercent)
	}
	return sum
}

// Total は、明細と割引率から注文の税込み額を求める。
func Total(lines []Line, discountPercent DiscountPercent) Money {
	return Order{Lines: lines, DiscountPercent: discountPercent}.Total()
}
