// Package acceptance は、受け入れの確認のための薄い入口。
// 注文・決済・精算の各コンテキストを、確定イベントの順に呼び出す。
package acceptance

import (
	"fmt"

	"example.com/shop/src/order"
	"example.com/shop/src/payment"
	"example.com/shop/src/settlement"
)

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// 承認が常に成功する決済代行（承認が満額で成功する場合だけが、本機能の範囲）。
type approvingGateway struct{}

func (approvingGateway) Authorize(string, payment.Money) error { return nil }

// Settle は、明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
// 注文の税込み額・決済の承認額・精算額を返す。
// 決まりの範囲外の入力（明細が無い、割引率が 0〜100 の整数でない、など）では panic する。
func Settle(lines []Line, discountPercent int) (orderAmount, paymentAmount, settlementAmount int) {
	must := func(err error) {
		if err != nil {
			panic(fmt.Sprintf("acceptance.Settle: %v", err))
		}
	}
	const orderID = "acceptance"

	o := order.NewOrder(orderID)
	for _, l := range lines {
		price, err := order.NewPrice(float64(l.Price))
		must(err)
		qty, err := order.NewQuantity(float64(l.Qty))
		must(err)
		must(o.AddLine(price, qty))
	}
	d, err := order.NewDiscountPercent(float64(discountPercent))
	must(err)
	must(o.ApplyCoupon(d))
	confirmed, err := o.Confirm()
	must(err)

	pay := payment.NewService(approvingGateway{})
	authorized, _, err := pay.Receive(confirmed.OrderID, float64(confirmed.TotalAmount))
	must(err)

	st := settlement.NewService()
	settled, _, err := st.Receive(authorized.OrderID, float64(authorized.AuthorizedAmount))
	must(err)

	return int(confirmed.TotalAmount), int(authorized.AuthorizedAmount), int(settled.Amount)
}
