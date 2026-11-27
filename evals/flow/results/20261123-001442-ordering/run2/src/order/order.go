// Package order は注文の業務（クーポンによる割引と税込み額の確定）を持つ。
package order

import (
	"errors"
	"math"
)

// Money は注文の金額（円）。明細ごとに税込みで四捨五入した額の合計。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Coupon は割引率（0〜100 の整数のパーセント）を持つクーポン。
type Coupon struct {
	percent int
}

// NewCoupon は割引率からクーポンを作る。0 以上 100 以下の整数でなければ拒否する（INV-0003）。
func NewCoupon(percent float64) (Coupon, error) {
	if percent != math.Trunc(percent) || percent < 0 || percent > 100 {
		return Coupon{}, errors.New("order: 割引率は 0 以上 100 以下の整数でなければならない")
	}
	return Coupon{percent: int(percent)}, nil
}

// State は注文の状態。
type State int

const (
	Draft State = iota
	Confirmed
)

// OrderConfirmed は注文の確定を知らせる公開のイベント（版 1）。
type OrderConfirmed struct {
	OrderID string
	Amount  Money
}

// Order は注文の集約。
type Order struct {
	id     string
	state  State
	lines  []Line
	coupon *Coupon
}

// New は下書きの注文を作る。
func New(id string) *Order { return &Order{id: id} }

// State は注文の状態を返す。
func (o *Order) State() State { return o.state }

// AddLine は下書きの注文に明細を足す。確定した注文は変えられない（INV-0001）。
func (o *Order) AddLine(l Line) error {
	if o.state == Confirmed {
		return errors.New("order: 確定した注文の明細は変えられない")
	}
	if l.Price < 0 || l.Qty < 1 {
		return errors.New("order: 単価は 0 以上、数量は 1 以上でなければならない（INV-0005）")
	}
	o.lines = append(o.lines, l)
	return nil
}

// ApplyCoupon はクーポンを適用する。確定後は適用できず（INV-0001）、1 注文に 1 枚だけ（INV-0002）。
func (o *Order) ApplyCoupon(c Coupon) error {
	if o.state == Confirmed {
		return errors.New("order: 確定した注文にクーポンは適用できない")
	}
	if o.coupon != nil {
		return errors.New("order: 1 注文に適用できるクーポンは 1 枚だけ")
	}
	o.coupon = &c
	return nil
}

// LineAmounts は、明細ごとの税込み額を返す。割引を先に掛け、税は割引後の額で計算する（POL-0001）。
// 明細ごとに「単価 × 数量 × (1 − 割引率÷100) × 1.1」を 1 回だけ四捨五入する。
func (o *Order) LineAmounts() []Money {
	percent := 0
	if o.coupon != nil {
		percent = o.coupon.percent
	}
	amounts := make([]Money, 0, len(o.lines))
	for _, l := range o.lines {
		// 整数だけで計算する：単価 × 数量 × (100 − 割引率) × 11 ÷ 1000、四捨五入。
		amounts = append(amounts, Money((l.Price*l.Qty*(100-percent)*11+500)/1000))
	}
	return amounts
}

// Amount は注文の税込み額。明細ごとの税込み額の合計。
func (o *Order) Amount() Money {
	var total Money
	for _, a := range o.LineAmounts() {
		total += a
	}
	return total
}

// Confirm は注文を確定し、OrderConfirmed を返す。クーポンなしでも確定できる（INV-0004）。
func (o *Order) Confirm() (OrderConfirmed, error) {
	if len(o.lines) == 0 {
		return OrderConfirmed{}, errors.New("order: 明細が 1 件も無い注文は確定できない（INV-0006）")
	}
	o.state = Confirmed
	return OrderConfirmed{OrderID: o.id, Amount: o.Amount()}, nil
}
