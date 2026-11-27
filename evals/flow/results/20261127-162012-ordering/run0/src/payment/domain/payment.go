// Package domain は決済コンテキストの業務の決まりを持つ。
package domain

// Money は金額（円。小数なし）。
type Money int

// Payment は決済の集約。
type Payment struct {
	amount Money
}

// Authorize は、注文の税込み額（整数円）をそのまま承認額として承認する。
// 合計を丸め直さない（INV-0003）。
// 「注文が確定している」前提は、呼び出す側が守る（この入口は金額しか受け取らない）。
func Authorize(orderAmount Money) Payment {
	return Payment{amount: orderAmount}
}

// Amount は承認額。
func (p Payment) Amount() Money { return p.amount }
