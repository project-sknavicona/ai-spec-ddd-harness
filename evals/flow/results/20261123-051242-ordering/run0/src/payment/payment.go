// Package payment は決済のコンテキスト。注文が丸めた額（円）をそのまま承認する。
package payment

// Money は円（小数なし）の金額。
type Money int

// Status は決済の状態。
type Status int

const (
	Authorized Status = iota
	Failed
	Cancelled
)

// Payment は決済の集約。
type Payment struct {
	Status Status
	Amount Money // 承認額。失敗・取消では 0
}

// Authorize は、注文の額（整数の円）を、計算し直さずに承認する（INV-0004）。
func Authorize(orderAmount Money) Payment {
	return Payment{Status: Authorized, Amount: orderAmount}
}

// Fail は決済の失敗（承認の前）。
func Fail() Payment { return Payment{Status: Failed} }

// Cancel は決済の取消（承認の前）。
func Cancel() Payment { return Payment{Status: Cancelled} }
