// Package payment は決済コンテキスト。
package payment

// Money は金額（円、小数点以下なし）。
type Money int

// Payment は決済（集約）。Amount は承認額。
type Payment struct {
	Amount Money
}

// Authorize は、注文が確定した請求額（整数の円）から、決済の承認額を返す。
// 税込みの合計の四捨五入は、入力が整数なので値を変えない。割引は再計算しない。
func Authorize(orderAmount Money) Money {
	return Payment{Amount: orderAmount}.Amount
}
