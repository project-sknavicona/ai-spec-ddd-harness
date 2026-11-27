package payment

// Money は円（整数）の金額。
type Money int

// Authorization は決済の承認。
type Authorization struct {
	OrderID string
	Amount  Money
}

// PaymentAuthorized は承認の通知。
type PaymentAuthorized struct {
	OrderID string
	Amount  Money
}

// Authorize は、注文確定の額をそのまま承認額として承認する。計算し直さない。
func Authorize(orderID string, orderAmount Money) (Authorization, PaymentAuthorized) {
	a := Authorization{OrderID: orderID, Amount: orderAmount}
	return a, PaymentAuthorized{OrderID: a.OrderID, Amount: a.Amount}
}
