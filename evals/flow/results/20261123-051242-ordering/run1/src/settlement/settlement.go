// Package settlement は精算のコンテキスト。決済の承認額（整数の円）をそのまま精算額とする。
// 会計システムは合計の 1 円未満を切り捨てるが、受け取る額が整数の円なので結果に影響しない。
// 手数料は引かない（未決）。
package settlement

// Money は金額（円）。
type Money int

// Settlement は精算。
type Settlement struct {
	OrderID string
	Amount  Money // 精算額（円）
}

// Settle は、決済の承認額（円）をそのまま精算額とする。
func Settle(orderID string, authorizedAmount Money) Settlement {
	return Settlement{OrderID: orderID, Amount: authorizedAmount}
}
