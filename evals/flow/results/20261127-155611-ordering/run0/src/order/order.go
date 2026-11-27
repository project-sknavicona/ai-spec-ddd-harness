// Package order は注文コンテキスト。クーポンの割引と税込み額の計算を担う。
package order

import (
	"errors"
	"fmt"
	"math"
	"math/big"
)

// ErrDomain は、決まりの範囲外の操作を拒否したことを表す。
var ErrDomain = errors.New("ドメインエラー")

func domainErr(format string, a ...any) error {
	return fmt.Errorf("%w: %s", ErrDomain, fmt.Sprintf(format, a...))
}

// Money は円単位の整数の金額。
type Money int64

// DiscountPercent は割引率（パーセント、0〜100 の整数）。
type DiscountPercent int

// TaxRate は消費税率（パーセント）。
type TaxRate int

// StandardTaxRate は消費税率 10%（1 種類だけ）。
const StandardTaxRate TaxRate = 10

// Quantity は数量（1 以上の整数）。
type Quantity int

// 範囲を超える値は整数として受け付けない（2^53 は float64 が整数を正確に持てる上限）。
func asInteger(v float64) (int64, bool) {
	if math.IsNaN(v) || math.IsInf(v, 0) || v != math.Trunc(v) || math.Abs(v) > 1<<53 {
		return 0, false
	}
	return int64(v), true
}

// NewDiscountPercent は、0〜100 の整数だけを受け付ける。
func NewDiscountPercent(v float64) (DiscountPercent, error) {
	n, ok := asInteger(v)
	if !ok || n < 0 || n > 100 {
		return 0, domainErr("割引率は 0〜100 の整数: %v", v)
	}
	return DiscountPercent(n), nil
}

// NewPrice は、0 以上の整数（円）だけを受け付ける。
func NewPrice(v float64) (Money, error) {
	n, ok := asInteger(v)
	if !ok || n < 0 {
		return 0, domainErr("単価は 0 以上の整数: %v", v)
	}
	return Money(n), nil
}

// NewQuantity は、1 以上の整数だけを受け付ける。
func NewQuantity(v float64) (Quantity, error) {
	n, ok := asInteger(v)
	if !ok || n < 1 {
		return 0, domainErr("数量は 1 以上の整数: %v", v)
	}
	return Quantity(n), nil
}

// Line は明細。
type Line struct {
	Price Money
	Qty   Quantity
}

// State は注文の状態。
type State string

const (
	StateDraft     State = "draft"
	StateConfirmed State = "confirmed"
)

// 注文が出すイベント。
type (
	OrderLineAdded struct{ OrderID string }
	CouponApplied  struct {
		OrderID  string
		Discount DiscountPercent
	}
	// OrderConfirmed の TotalAmount は、明細ごとに四捨五入した税込み額の合計（円単位の整数）。
	OrderConfirmed struct {
		OrderID     string
		TotalAmount Money
	}
)

// Order は注文の集約。
type Order struct {
	id            string
	lines         []Line
	discount      DiscountPercent
	couponApplied bool
	state         State
	events        []any
}

// NewOrder は、確定前の注文を作る。
func NewOrder(id string) *Order {
	return &Order{id: id, state: StateDraft}
}

func (o *Order) State() State              { return o.state }
func (o *Order) Discount() DiscountPercent { return o.discount }
func (o *Order) Lines() []Line             { return append([]Line(nil), o.lines...) }
func (o *Order) Events() []any             { return append([]any(nil), o.events...) }

func (o *Order) requireDraft() error {
	if o.state != StateDraft {
		return domainErr("確定した注文は変えられない")
	}
	return nil
}

// AddLine は明細を足す（INV-0002・INV-0005）。
func (o *Order) AddLine(price Money, qty Quantity) error {
	if err := o.requireDraft(); err != nil {
		return err
	}
	if price < 0 || qty < 1 {
		return domainErr("単価は 0 以上、数量は 1 以上: %d, %d", price, qty)
	}
	o.lines = append(o.lines, Line{price, qty})
	o.events = append(o.events, OrderLineAdded{o.id})
	return nil
}

// ApplyCoupon は、クーポンを 1 回だけ適用する（INV-0001・INV-0002）。
func (o *Order) ApplyCoupon(d DiscountPercent) error {
	if err := o.requireDraft(); err != nil {
		return err
	}
	if d < 0 || d > 100 {
		return domainErr("割引率は 0〜100: %d", d)
	}
	if o.couponApplied {
		return domainErr("クーポンは 1 注文に 1 回だけ")
	}
	o.discount, o.couponApplied = d, true
	o.events = append(o.events, CouponApplied{o.id, d})
	return nil
}

// lineAmount は、明細の税込み額（INV-0007）。
// 単価 × 数量 × (100 − 割引率) ÷ 100 × (100 + 税率) ÷ 100 を、途中で丸めず、
// 整数（big.Int）で計算し、最後に 1 回だけ四捨五入（0.5 は切り上げ）する。
func lineAmount(l Line, d DiscountPercent, tax TaxRate) *big.Int {
	n := big.NewInt(int64(l.Price))
	n.Mul(n, big.NewInt(int64(l.Qty)))
	n.Mul(n, big.NewInt(int64(100-d)))
	n.Mul(n, big.NewInt(int64(100+tax)))
	n.Add(n, big.NewInt(5000))
	return n.Quo(n, big.NewInt(10000))
}

// Confirm は注文を確定し、明細ごとの税込み額の合計を持つイベントを返す（INV-0006）。
func (o *Order) Confirm() (OrderConfirmed, error) {
	if err := o.requireDraft(); err != nil {
		return OrderConfirmed{}, err
	}
	if len(o.lines) == 0 {
		return OrderConfirmed{}, domainErr("明細が 0 行の注文は確定できない")
	}
	sum := new(big.Int)
	for _, l := range o.lines {
		sum.Add(sum, lineAmount(l, o.discount, StandardTaxRate))
	}
	// 決済と精算が整数として正確に受け取れる上限（2^53）を超える合計は、確定の前に拒否する。
	if sum.Cmp(big.NewInt(1<<53)) > 0 {
		return OrderConfirmed{}, domainErr("金額が大きすぎる")
	}
	ev := OrderConfirmed{OrderID: o.id, TotalAmount: Money(sum.Int64())}
	o.state = StateConfirmed
	o.events = append(o.events, ev)
	return ev, nil
}
