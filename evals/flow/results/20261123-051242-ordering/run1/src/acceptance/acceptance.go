// Package acceptance は、受け入れの確認のための薄い入口。
// 業務の判断（割引・端数・順序）は持たず、注文・決済・精算の各コンテキストを呼ぶだけにする。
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
// 注文が受け付けられないときは、すべて 0 を返す。
func Settle(lines []Line, discountPercent int) (orderAmount, paymentAmount, settlementAmount int) {
	ls := make([]order.Line, len(lines))
	for i, l := range lines {
		ls[i] = order.Line{Price: float64(l.Price), Qty: float64(l.Qty)}
	}
	o := order.NewOrder(ls)
	if discountPercent != 0 {
		if err := o.ApplyCoupon(order.Coupon{DiscountPercent: order.DiscountRate(discountPercent)}); err != nil {
			return 0, 0, 0
		}
	}
	confirmed, err := o.Confirm("ACCEPTANCE")
	if err != nil {
		return 0, 0, 0
	}
	authorized := payment.Authorize(confirmed.OrderID, payment.Money(confirmed.Amount))
	settled := settlement.Settle(authorized.OrderID, settlement.Money(authorized.Amount))
	return int(confirmed.Amount), int(authorized.Amount), int(settled.Amount)
}
