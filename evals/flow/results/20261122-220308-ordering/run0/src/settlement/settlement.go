// Package settlement は精算の業務を持つ。決済が完了した額をそのまま計上し、丸め直さない。
package settlement

import "example.com/shop/src/payment"

// Money は円（小数点以下なし）の額。
type Money int64

// Settlement は計上の記録。
type Settlement struct {
	OrderID string
	Amount  Money
}

// Record は決済の完了で知らされた額をそのまま計上する（0 円も計上する）。
func Record(c payment.PaymentCompleted) Settlement {
	return Settlement{OrderID: c.OrderID, Amount: Money(c.Amount)}
}
