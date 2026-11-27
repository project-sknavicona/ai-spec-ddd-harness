// Package order は注文のコンテキスト。クーポンの割引と税込み額の計算を持つ。
package order

import (
	"errors"
	"math"
)

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
// 整数かどうかを注文が確かめられるよう、数値として受け取る（INV-0006）。
type Line struct {
	Price float64
	Qty   float64
}

// Money は金額（円）。
type Money int

// DiscountRate は割引率（パーセント）。整数かどうかを確かめるため、数値として受け取る。
type DiscountRate float64

// Coupon は割引率（パーセント）を持つ割引券。利用回数・有効期限は持たない。
type Coupon struct {
	DiscountPercent DiscountRate
}

// State は注文の状態。
type State int

const (
	Draft State = iota
	Confirmed
)

// OrderConfirmed は注文確定の公開イベント（版 1）。割引率は載せない。
type OrderConfirmed struct {
	OrderID string
	Amount  Money // 割引後の税込み額（円）
}

var (
	ErrAlreadyConfirmed = errors.New("確定した注文は変えられない")
	ErrNoLines          = errors.New("明細が 0 件")
	ErrInvalidPrice     = errors.New("税抜き単価は 0 以上の整数の円でなければならない")
	ErrInvalidQty       = errors.New("数量は 1 以上の整数でなければならない")
	ErrInvalidDiscount  = errors.New("割引率は 0 から 100 までの整数でなければならない")
	ErrTooManyCoupons   = errors.New("クーポンは 1 注文に 1 枚まで")
)

// Order は注文の集約。
type Order struct {
	state   State
	lines   []Line
	coupons []Coupon
	amount  Money
}

// NewOrder は下書きの注文を作る。
func NewOrder(lines []Line) *Order {
	return &Order{lines: append([]Line(nil), lines...)}
}

// ApplyCoupon はクーポンを付ける。確定後は付けられない。
// 2 枚目は記録し、確定のときに注文の全体を拒否する（INV-0004）。
func (o *Order) ApplyCoupon(c Coupon) error {
	if o.state == Confirmed {
		return ErrAlreadyConfirmed
	}
	o.coupons = append(o.coupons, c)
	return nil
}

// ChangeLines は明細を変える。確定後は変えられない（INV-0005）。
func (o *Order) ChangeLines(lines []Line) error {
	if o.state == Confirmed {
		return ErrAlreadyConfirmed
	}
	o.lines = append([]Line(nil), lines...)
	return nil
}

// Confirm は注文を確定し、OrderConfirmed を返す。拒否するときは、状態を変えない。
func (o *Order) Confirm(orderID string) (OrderConfirmed, error) {
	if o.state == Confirmed {
		return OrderConfirmed{}, ErrAlreadyConfirmed
	}
	if len(o.coupons) > 1 {
		return OrderConfirmed{}, ErrTooManyCoupons
	}
	percent := 0
	if len(o.coupons) == 1 {
		p := o.coupons[0].DiscountPercent
		if !isWhole(float64(p)) || p < 0 || p > 100 {
			return OrderConfirmed{}, ErrInvalidDiscount
		}
		percent = int(p)
	}
	if len(o.lines) == 0 {
		return OrderConfirmed{}, ErrNoLines
	}
	var total Money
	for _, l := range o.lines {
		if !isWhole(l.Price) || l.Price < 0 {
			return OrderConfirmed{}, ErrInvalidPrice
		}
		if !isWhole(l.Qty) || l.Qty < 1 {
			return OrderConfirmed{}, ErrInvalidQty
		}
		total += Money(lineAmount(int(l.Price), int(l.Qty), percent))
	}
	o.amount = total
	o.state = Confirmed
	return OrderConfirmed{OrderID: orderID, Amount: total}, nil
}

// lineAmount は、明細 1 件の税込み額。
// 単価 × 数量 × (1 − 割引率) × 1.1 を、整数の演算で求めて四捨五入する（浮動小数点を使わない）。
// 割引率はパーセントなので、(100 − 割引率) / 100 × 11 / 10 = (100 − 割引率) × 11 / 1000。
func lineAmount(price, qty, percent int) int {
	n := price * qty * (100 - percent) * 11
	return (n + 500) / 1000
}

func isWhole(f float64) bool {
	return !math.IsNaN(f) && !math.IsInf(f, 0) && f == math.Trunc(f)
}

func (o *Order) State() State { return o.state }

// Lines は明細の写しを返す。
func (o *Order) Lines() []Line { return append([]Line(nil), o.lines...) }

// Amount は確定した税込み額。確定前は 0。
func (o *Order) Amount() Money { return o.amount }

// DiscountPercent は付いているクーポンの割引率。無ければ 0。
func (o *Order) DiscountPercent() DiscountRate {
	if len(o.coupons) == 0 {
		return 0
	}
	return o.coupons[0].DiscountPercent
}
