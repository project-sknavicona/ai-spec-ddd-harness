package order

// Money は円（整数）の金額。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Order は注文。DiscountPercent はクーポンの割引率（パーセントの整数、0〜100。クーポンが無ければ 0）。
type Order struct {
	Lines           []Line
	DiscountPercent int
}

// OrderConfirmed は注文確定の通知。Amount は注文の税込み合計額。
type OrderConfirmed struct {
	OrderID string
	Amount  Money
}

// TaxIncluded は明細の税込み額。割引率は 0〜100 の整数であることを、呼び出し側の前提とする（範囲外の扱いは仕様に無い）。
// 単価 × 数量 × (1 − 割引率/100) × 1.1 を、整数で計算し、円未満を四捨五入（0.5 は切り上げ）する。
func (l Line) TaxIncluded(discountPercent int) Money {
	n := l.Price * l.Qty * (100 - discountPercent) * 11 // 1000 倍した値
	return Money((n + 500) / 1000)
}

// Total は注文の税込み合計額。四捨五入した明細の税込み額の和。
func (o Order) Total() Money {
	var sum Money
	for _, l := range o.Lines {
		sum += l.TaxIncluded(o.DiscountPercent)
	}
	return sum
}

// Confirm は注文を確定する。
func (o Order) Confirm(orderID string) OrderConfirmed {
	return OrderConfirmed{OrderID: orderID, Amount: o.Total()}
}
