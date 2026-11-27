// Package domain は注文のドメイン層。クーポンの適用による割引を含む。
package domain

// Money は円（小数なし）。
type Money int64

// taxPercent は税率（%）。税率は 1 種類（FEAT-0001 の前提）。
const taxPercent = 10

// Coupon は率引きのクーポン。有効かどうかの判定は注文の外で済んでいる前提。
type Coupon struct{ PercentOff int }

// Line は注文の明細（税抜き）。
type Line struct{ Price Money }

// Order は注文。1 注文に適用できるクーポンは 1 枚。
type Order struct {
	lines  []Line
	coupon *Coupon
}

func NewOrder(lines ...Line) *Order { return &Order{lines: lines} }

func (o *Order) ApplyCoupon(c Coupon) { o.coupon = &c }

// discountOf は明細ごとの割引額。1 円未満は切り捨て（REQ-0001-02）。
func (o *Order) discountOf(l Line) Money {
	if o.coupon == nil {
		return 0
	}
	return l.Price * Money(o.coupon.PercentOff) / 100
}

// Discount は注文全体の割引額（明細ごとの割引額の合計）。
func (o *Order) Discount() Money {
	var sum Money
	for _, l := range o.lines {
		sum += o.discountOf(l)
	}
	return sum
}

// Total は税込みの合計。税の計算の前に割り引き（POL-0001）、
// 明細ごとに四捨五入してから合計する（ordering の Money の規約）。
func (o *Order) Total() Money {
	var sum Money
	for _, l := range o.lines {
		after := l.Price - o.discountOf(l)
		sum += (after*(100+taxPercent) + 50) / 100
	}
	return sum
}
