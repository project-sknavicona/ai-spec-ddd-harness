// Package payment は決済のコンテキスト。注文が丸めた額をそのまま承認し、計算し直さない。
package payment

// Money は金額（円）。
type Money int

// Payment は決済の集約。
type Payment struct {
	OrderID string
	Amount  Money
}

// PaymentAuthorized は決済承認の公開イベント（版 1）。割引の情報は載せない。
type PaymentAuthorized struct {
	OrderID string
	Amount  Money // 承認額（円）
}

// Authorize は、注文の税込み額（円）をそのまま承認額とする。
func Authorize(orderID string, orderAmount Money) PaymentAuthorized {
	p := Payment{OrderID: orderID, Amount: orderAmount}
	return PaymentAuthorized{OrderID: p.OrderID, Amount: p.Amount}
}
