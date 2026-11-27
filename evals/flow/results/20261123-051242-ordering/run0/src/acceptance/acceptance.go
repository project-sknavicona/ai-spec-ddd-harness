// Package acceptance は、受け入れの確認のための薄い入口。
// 注文・決済・精算の各コンテキストを順に呼び出すだけで、業務の決まりは持たない。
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
// 入力が不正で注文を確定できないときは、0, 0, 0 を返す（戻り値の形が決まっているため。
// 不正な入力の確かめは order のテストで行う）。
func Settle(lines []Line, discountPercent int) (order_, payment_, settlement_ int) {
	ls := make([]order.Line, len(lines))
	for i, l := range lines {
		ls[i] = order.Line{Price: l.Price, Qty: l.Qty}
	}
	var coupons []int
	if discountPercent != 0 {
		coupons = []int{discountPercent}
	}
	o, err := order.Confirm(ls, coupons)
	if err != nil {
		return 0, 0, 0
	}
	p := payment.Authorize(payment.Money(o.Amount))
	s, ok := settlement.Record(p)
	if !ok {
		return int(o.Amount), int(p.Amount), 0
	}
	return int(o.Amount), int(p.Amount), int(s.Amount)
}
