// Package domain は精算のドメイン層。
package domain

type Money int64

// Settle は承認額から会計計上額を求める。会計システムの規約（合計の 1 円未満は
// 切り捨て）に従う。承認額は整数の円なので、値は変わらない（TR-0002）。
func Settle(authorized Money) Money {
	return authorized
}
