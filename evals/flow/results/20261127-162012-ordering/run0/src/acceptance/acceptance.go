// Package acceptance は受け入れの確認のための薄い入口。業務の判断は置かない。
package acceptance

import (
	order "example.com/shop/src/order/domain"
	payment "example.com/shop/src/payment/domain"
	settlement "example.com/shop/src/settlement/domain"
)

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Settle は、明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
// 注文の税込み額・決済の承認額・精算額を返す。
// 割引率が範囲外で注文を確定できないときは panic する。
func Settle(lines []Line, discountPercent int) (orderAmount, paymentAmount, settlementAmount int) {
	ls := make([]order.Line, len(lines))
	for i, l := range lines {
		ls[i] = order.Line{Price: l.Price, Qty: l.Qty}
	}
	o := order.NewOrder(ls, discountPercent)
	if err := o.Confirm(); err != nil {
		panic(err)
	}
	p := payment.Authorize(payment.Money(o.TaxIncluded()))
	s := settlement.Settle(settlement.Money(p.Amount()))
	return int(o.TaxIncluded()), int(p.Amount()), int(s.Amount())
}
