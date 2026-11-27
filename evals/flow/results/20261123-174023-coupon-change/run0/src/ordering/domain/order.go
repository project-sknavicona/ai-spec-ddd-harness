// Package ordering は注文コンテキストの業務の規則を持つ。
package ordering

// Money は金額（円）。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Order は注文。DiscountPercent は割引率のクーポンの割引率（パーセント）、
// DiscountAmount は定額のクーポンの割引額（円）。どちらか一方だけが 0 以外になる。クーポンが無ければ、どちらも 0。
type Order struct {
	Lines           []Line
	DiscountPercent int
	DiscountAmount  int
}

// TaxIncludedAmount は注文の税込み額を返す。
// 割引は税の計算の前にかけ、明細ごとに税込み額を四捨五入して合計する（INV-0001・POL-0001）。
// 誤差が出ないよう整数で計算する：単価 × 数量 × (100 − 割引率) × 110 を 10000 で割って四捨五入する。
func (o Order) TaxIncludedAmount() Money {
	if o.DiscountAmount > 0 {
		return o.fixedAmountTaxIncluded()
	}
	total := 0
	for _, l := range o.Lines {
		scaled := l.Price * l.Qty * (100 - o.DiscountPercent) * 110
		total += (scaled + 5000) / 10000
	}
	return Money(total)
}

// fixedAmountTaxIncluded は、定額のクーポンの注文の税込み額を返す（POL-0002）。
// 定額は税抜き合計を上限とし、明細の税抜き額の比で配る。配分は 1 円未満を切り捨て、
// 余った円は、税抜き額が最も大きい明細（同額なら先の明細）に足す。配分後の税抜き額から、明細ごとに税込み額を求める。
func (o Order) fixedAmountTaxIncluded() Money {
	bases := make([]int, len(o.Lines))
	sum := 0
	largest := 0
	for i, l := range o.Lines {
		bases[i] = l.Price * l.Qty
		sum += bases[i]
		if bases[i] > bases[largest] {
			largest = i
		}
	}
	if sum == 0 {
		return 0
	}
	discount := o.DiscountAmount
	if discount > sum {
		discount = sum
	}
	shares := make([]int, len(bases))
	allocated := 0
	for i, b := range bases {
		shares[i] = discount * b / sum
		allocated += shares[i]
	}
	shares[largest] += discount - allocated

	total := 0
	for i, b := range bases {
		total += ((b-shares[i])*110 + 50) / 100
	}
	return Money(total)
}
