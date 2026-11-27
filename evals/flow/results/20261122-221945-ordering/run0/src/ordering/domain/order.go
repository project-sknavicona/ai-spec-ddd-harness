// Package domain は注文（ordering）の集約を持つ。
package domain

import (
	"errors"
	"math/big"
)

var (
	ErrNotDraft             = errors.New("draft でない注文にはクーポンを適用できない")
	ErrCouponAlreadyApplied = errors.New("クーポンは 1 注文に 1 枚まで")
	ErrInvalidCoupon        = errors.New("クーポンの値が範囲外")
	ErrInvalidLine          = errors.New("明細の税抜き額は 1 円以上でなければならない")
)

// State は注文の状態。
type State string

const (
	StateDraft     State = "draft"
	StateConfirmed State = "confirmed"
	StateCancelled State = "cancelled"
)

// CouponKind は定額か定率か。
type CouponKind string

const (
	Fixed CouponKind = "fixed" // 円
	Rate  CouponKind = "rate"  // %
)

// Coupon は適用クーポン（ID と割引内容の記録）。
type Coupon struct {
	ID    string
	Kind  CouponKind
	Value *big.Rat
}

func NewFixedCoupon(id string, yen *big.Rat) Coupon    { return Coupon{id, Fixed, yen} }
func NewRateCoupon(id string, percent *big.Rat) Coupon { return Coupon{id, Rate, percent} }

func (c Coupon) valid() bool {
	if c.Value == nil {
		return false
	}
	switch c.Kind {
	case Fixed:
		return c.Value.IsInt() && c.Value.Sign() > 0
	case Rate:
		return c.Value.Sign() > 0 && c.Value.Cmp(big.NewRat(100, 1)) <= 0
	}
	return false
}

// Money は円の金額。端数処理の規約は model.yaml の Money に従う（明細ごとに四捨五入）。
type Money int64

// DiscountAmount は明細ごとの割引額（税抜き、円）。
type DiscountAmount int64

// OrderConfirmed は公開の契約（版 1）。Amount は割引後の税込み額の合計。
type OrderConfirmed struct {
	OrderID string
	Amount  Money
}

// Line は明細。金額は円。
type Line struct {
	Net              int64 // 割引前（税抜き）
	Discount         DiscountAmount
	NetAfterDiscount int64
	Gross            Money // 割引後の税込み（四捨五入済み）
}

// Order は注文の集約。
type Order struct {
	id     string
	state  State
	nets   []int64
	coupon *Coupon
}

func NewOrder(id string) *Order { return &Order{id: id, state: StateDraft} }

func (o *Order) State() State    { return o.state }
func (o *Order) Coupon() *Coupon { return o.coupon }

// AddLine は draft の注文に明細を足す。割引は常に最新の明細から計算する（INV-0007）。
func (o *Order) AddLine(net int64) error {
	if o.state != StateDraft {
		return ErrNotDraft
	}
	if net < 1 {
		return ErrInvalidLine
	}
	o.nets = append(o.nets, net)
	return nil
}

// ApplyCoupon はクーポンを適用する（INV-0002・0004・0006）。
func (o *Order) ApplyCoupon(c Coupon) error {
	if o.state != StateDraft {
		return ErrNotDraft
	}
	if o.coupon != nil {
		return ErrCouponAlreadyApplied
	}
	if !c.valid() {
		return ErrInvalidCoupon
	}
	c.Value = new(big.Rat).Set(c.Value) // 呼び出し側の値と共有しない
	o.coupon = &c
	return nil
}

func (o *Order) Confirm() (OrderConfirmed, error) {
	if o.state != StateDraft {
		return OrderConfirmed{}, ErrNotDraft
	}
	o.state = StateConfirmed
	return OrderConfirmed{OrderID: o.id, Amount: o.Total()}, nil
}

// Cancel は draft の注文だけを取り消す（INV-0009）。確定後の取消と返金は扱わない。
func (o *Order) Cancel() error {
	if o.state != StateDraft {
		return ErrNotDraft
	}
	o.state = StateCancelled
	return nil
}

// Lines は割引と税を計算した明細を返す。
func (o *Order) Lines() []Line {
	discounts := o.discounts()
	out := make([]Line, len(o.nets))
	for i, net := range o.nets {
		after := net - discounts[i]
		out[i] = Line{Net: net, Discount: DiscountAmount(discounts[i]), NetAfterDiscount: after, Gross: grossOf(after)}
	}
	return out
}

// Total は割引後の税込み額の合計。
func (o *Order) Total() Money {
	var t Money
	for _, l := range o.Lines() {
		t += l.Gross
	}
	return t
}

// discounts は明細ごとの割引額（税抜き）を求める（POL-0001・INV-0003・INV-0005）。
func (o *Order) discounts() []int64 {
	d := make([]int64, len(o.nets))
	if o.coupon == nil {
		return d
	}
	switch o.coupon.Kind {
	case Rate:
		for i, net := range o.nets {
			x := new(big.Rat).Mul(big.NewRat(net, 1), o.coupon.Value)
			x.Quo(x, big.NewRat(100, 1))
			d[i] = min(roundHalfUp(x), net)
		}
	case Fixed:
		var sum int64
		for _, net := range o.nets {
			sum += net
		}
		if o.coupon.Value.Cmp(big.NewRat(sum, 1)) >= 0 {
			copy(d, o.nets)
			return d
		}
		// 累積の按分額を四捨五入し、前の累積との差を各明細の割引額にする。
		var cum, prev int64
		for i, net := range o.nets {
			cum += net
			x := new(big.Rat).Mul(o.coupon.Value, big.NewRat(cum, sum))
			cur := roundHalfUp(x)
			d[i] = cur - prev
			prev = cur
		}
	}
	return d
}

// grossOf は税抜き額に税率 10% をかけ、四捨五入した税込み額（POL-0002）。
func grossOf(net int64) Money {
	return Money(roundHalfUp(big.NewRat(net*11, 10)))
}

func roundHalfUp(x *big.Rat) int64 {
	x = new(big.Rat).Add(x, big.NewRat(1, 2))
	q := new(big.Int).Div(x.Num(), x.Denom()) // 分母は正。切り捨て（床）
	return q.Int64()
}
