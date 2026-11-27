// Package settlement は精算コンテキストの業務の規則を持つ。
package settlement

// Money は金額（円）。
type Money int

// SettledAmount は精算額を返す。決済が承認した額（整数）をそのまま受け取り、再計算しない（TR-0002）。
func SettledAmount(approvedAmount Money) Money {
	return approvedAmount
}
