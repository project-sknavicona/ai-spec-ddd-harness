// Package acceptance は、受け入れの確認のための薄い入口。
// 注文・決済・精算の各コンテキストを順に呼び出すだけで、業務の判断は持たない。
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
	confirmed := order.Order{Lines: ls, DiscountPercent: discountPercent}.Confirm("order-1")

	_, authorized := payment.Authorize(confirmed.OrderID, payment.Money(confirmed.Amount))
	_, settled := settlement.Settle(authorized.OrderID, settlement.Money(authorized.Amount))

	return int(confirmed.Amount), int(authorized.Amount), int(settled.Amount)
}
