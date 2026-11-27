// Package ordering は注文コンテキストの業務の規則を持つ。
package ordering

// Money は金額（円）。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Order は注文。DiscountPercent はクーポンの割引率（パーセント。クーポンが無ければ 0）。
type Order struct {
	Lines           []Line
	DiscountPercent int
}

// TaxIncludedAmount は注文の税込み額を返す。
// 割引は税の計算の前にかけ、明細ごとに税込み額を四捨五入して合計する（INV-0001・POL-0001）。
// 誤差が出ないよう整数で計算する：単価 × 数量 × (100 − 割引率) × 110 を 10000 で割って四捨五入する。
func (o Order) TaxIncludedAmount() Money {
	total := 0
	for _, l := range o.Lines {
		scaled := l.Price * l.Qty * (100 - o.DiscountPercent) * 110
		total += (scaled + 5000) / 10000
	}
	return Money(total)
}
