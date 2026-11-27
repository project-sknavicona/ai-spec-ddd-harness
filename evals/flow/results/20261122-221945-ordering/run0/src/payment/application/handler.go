// Package application は、注文の OrderConfirmed を受けて決済を進める（FLOW-0001、REL-0001）。
package application

import (
	ordering "example.com/shop/src/ordering/domain"
	payment "example.com/shop/src/payment/domain"
)

// OnOrderConfirmed は、OrderConfirmed の金額だけを承認額として決済を承認する。
// 承認額を別に指定することはできない（INV-0101）。
func OnOrderConfirmed(oc ordering.OrderConfirmed, g payment.Gateway) (payment.PaymentAuthorized, error) {
	return payment.NewPayment(payment.OrderConfirmed{
		OrderID: oc.OrderID,
		Amount:  payment.Money(oc.Amount),
	}).Authorize(g)
}
