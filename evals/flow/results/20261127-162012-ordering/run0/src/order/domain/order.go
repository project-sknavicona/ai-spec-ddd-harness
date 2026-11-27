// Package domain は注文コンテキストの業務の決まりを持つ。
package domain

import "errors"

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Money は金額（円。小数なし）。
type Money int

// State は注文の状態。
type State int

const (
	Draft State = iota
	Confirmed
)

// ErrInvalidDiscount は、割引率が 0 以上 100 未満でないとき（INV-0005）。
var ErrInvalidDiscount = errors.New("割引率は 0 以上 100 未満でなければならない")

// Order は注文の集約。割引率はパーセントの整数。クーポンが無いときは 0。
type Order struct {
	lines           []Line
	discountPercent int
	state           State
}

// NewOrder は draft の注文を作る。
func NewOrder(lines []Line, discountPercent int) *Order {
	return &Order{lines: append([]Line(nil), lines...), discountPercent: discountPercent}
}

// Confirm は注文を確定する。割引率が範囲外なら拒否し、draft のままにする。
func (o *Order) Confirm() error {
	if o.discountPercent < 0 || o.discountPercent >= 100 {
		return ErrInvalidDiscount
	}
	o.state = Confirmed
	return nil
}

// State は注文の状態を返す。
func (o *Order) State() State { return o.state }

// TaxIncluded は税込み額。明細ごとに「単価 × 数量 × (1 − 割引率) × 1.1」を
// 四捨五入し（INV-0001）、その合計を返す。整数で計算し、浮動小数の誤差を避ける。
// 単価・数量が負のとき、明細が 0 件のときは、仕様の範囲外（今回は扱わない）。
func (o *Order) TaxIncluded() Money {
	total := Money(0)
	for _, l := range o.lines {
		// 単価 × 数量 × (100 − 割引率) × 110 ÷ 10000 を四捨五入（half_up）
		n := l.Price * l.Qty * (100 - o.discountPercent) * 110
		total += Money((n + 5000) / 10000)
	}
	return total
}
