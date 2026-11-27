// Package application は、決済の PaymentAuthorized を受けて精算する（FLOW-0001、REL-0002）。
package application

import (
	payment "example.com/shop/src/payment/domain"
	settlement "example.com/shop/src/settlement/domain"
)

// OnPaymentAuthorized は、承認済みか承認不要の PaymentAuthorized の承認額で精算する（POL-0201）。
func OnPaymentAuthorized(a payment.PaymentAuthorized) (settlement.Settlement, error) {
	return settlement.Settle(settlement.Authorization{
		OrderID: a.OrderID,
		Amount:  settlement.Money(a.Amount),
		Kind:    settlement.Origin(a.Kind),
	})
}
