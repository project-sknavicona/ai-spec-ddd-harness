// Package payment は決済コンテキストの業務の規則を持つ。
package payment

// Money は金額（円）。
type Money int

// ApprovedAmount は決済の承認額を返す。注文の税込み額をそのまま受け取り、再計算しない（TR-0001）。
func ApprovedAmount(orderAmount Money) Money {
	return orderAmount
}
