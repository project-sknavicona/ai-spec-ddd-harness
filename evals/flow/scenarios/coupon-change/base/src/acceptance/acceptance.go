// Package acceptance は受け入れの確認のための、薄い入口。業務の規則は持たず、各コンテキストを呼ぶだけ。
package acceptance

import (
	ordering "example.com/shop/src/ordering/domain"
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
func Settle(lines []Line, discountPercent int) (order, payment_, settlement_ int) {
	ls := make([]ordering.Line, len(lines))
	for i, l := range lines {
		ls[i] = ordering.Line{Price: l.Price, Qty: l.Qty}
	}
	o := ordering.Order{Lines: ls, DiscountPercent: discountPercent}.TaxIncludedAmount()
	p := payment.ApprovedAmount(payment.Money(o))
	s := settlement.SettledAmount(settlement.Money(p))
	return int(o), int(p), int(s)
}
