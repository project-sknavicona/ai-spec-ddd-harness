// Package acceptance は受け入れの確認のための、薄い入口。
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
func Settle(lines []Line, discountPercent int) (orderAmount, paymentAmount, settlementAmount int) {
	ls := make([]order.Line, len(lines))
	for i, l := range lines {
		ls[i] = order.Line{Price: l.Price, Qty: l.Qty}
	}
	o := order.Total(ls, order.DiscountPercent(discountPercent))
	p := payment.Authorize(payment.Money(o))
	st := settlement.Settle(settlement.Money(p))
	return int(o), int(p), int(st)
}
