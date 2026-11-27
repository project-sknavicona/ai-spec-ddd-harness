// Package acceptance は、受け入れの確認のための薄い入口。業務の規則は持たず、
// 注文・決済・精算の各コンテキストを順に呼ぶだけである。
package acceptance

import (
	"example.com/shop/src/order"
	"example.com/shop/src/payment"
	"example.com/shop/src/settlement"
)

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Settle は、明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
// 注文の税込み額・決済の承認額・精算額を返す。
// 適用できないクーポン（割引率が範囲外）は拒否され、クーポンなしで進む。
func Settle(lines []Line, discountPercent int) (order_, payment_, settlement_ int) {
	o := order.New("acceptance")
	for _, l := range lines {
		_ = o.AddLine(order.Line{Price: l.Price, Qty: l.Qty})
	}
	if c, err := order.NewCoupon(float64(discountPercent)); err == nil {
		_ = o.ApplyCoupon(c)
	}
	ev, _ := o.Confirm()

	p := payment.New()
	_ = p.Authorize(payment.Money(ev.Amount))

	s := settlement.New()
	_ = s.Settle(settlement.Money(p.Approved()))

	return int(ev.Amount), int(p.Approved()), int(s.Amount())
}
