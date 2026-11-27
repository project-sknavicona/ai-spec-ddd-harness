// Package order は注文コンテキスト。請求額の計算とクーポンの割引を持つ。
package order

// Money は金額（円、小数点以下なし）。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Order は注文（集約）。DiscountPercent は、クーポンの割引率（0〜100 の整数、パーセント）。
// クーポンが無ければ 0。
type Order struct {
	Lines           []Line
	DiscountPercent int
}

// Total は、注文の請求額（税込み）を返す。
// 明細ごとに 単価 × 数量 × (100 − 割引率) ÷ 100 × 1.1 を、
// 整数演算で四捨五入（0.5 は切り上げ）してから合計する。
func (o Order) Total() Money {
	var total Money
	for _, l := range o.Lines {
		// × (100 − d) ÷ 100 × 11 ÷ 10 = × (100 − d) × 11 ÷ 1000
		scaled := l.Price * l.Qty * (100 - o.DiscountPercent) * 11
		total += Money((scaled + 500) / 1000)
	}
	return total
}

// Total は Order{lines, discountPercent}.Total() の短い書き方。
func Total(lines []Line, discountPercent int) Money {
	return Order{Lines: lines, DiscountPercent: discountPercent}.Total()
}
