// Package ordering は注文コンテキストの業務の規則を持つ。
package ordering

// Money は金額（円）。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Order は注文。DiscountPercent はクーポンの割引率（パーセント）、DiscountAmount は定額の割引額（円）。
// クーポンが無ければどちらも 0。どちらか一方だけが 0 以外になる。
type Order struct {
	Lines           []Line
	DiscountPercent int
	DiscountAmount  int
}

// TaxIncludedAmount は注文の税込み額を返す。
// 割引は税の計算の前にかけ、明細ごとに税込み額を四捨五入して合計する（INV-0001・POL-0001）。
// 誤差が出ないよう整数で計算する：単価 × 数量 × (100 − 割引率) × 110 を 10000 で割って四捨五入する。
//
// 定額の割引は、税抜き額（単価 × 数量）の比で明細へ按分し、1 円未満は切り捨てる。
// 余りの円は税抜き額が最大の明細（同額なら先の明細）へ足す。税抜きの合計を超えるときは合計まで引く。
func (o Order) TaxIncludedAmount() Money {
	if o.DiscountAmount > 0 {
		return o.fixedDiscountAmount()
	}
	total := 0
	for _, l := range o.Lines {
		scaled := l.Price * l.Qty * (100 - o.DiscountPercent) * 110
		total += (scaled + 5000) / 10000
	}
	return Money(total)
}

// fixedDiscountAmount は定額の割引を按分してから、明細ごとに税込み額を四捨五入して合計する。
func (o Order) fixedDiscountAmount() Money {
	sum, largest := 0, 0
	for i, l := range o.Lines {
		b := l.Price * l.Qty
		sum += b
		if b > o.Lines[largest].Price*o.Lines[largest].Qty {
			largest = i
		}
	}
	if sum == 0 {
		return 0
	}
	d := o.DiscountAmount
	if d > sum {
		d = sum
	}
	shares := make([]int, len(o.Lines))
	given := 0
	for i, l := range o.Lines {
		shares[i] = l.Price * l.Qty * d / sum
		given += shares[i]
	}
	shares[largest] += d - given
	total := 0
	for i, l := range o.Lines {
		total += ((l.Price*l.Qty-shares[i])*110 + 50) / 100
	}
	return Money(total)
}
