// Package domain は決済のドメイン層。
package domain

type Money int64

// Authorization は決済の承認。
type Authorization struct{ Amount Money }

// Authorize は注文が丸めた合計をそのまま承認額にする（TR-0001：計算し直さない）。
func Authorize(orderTotal Money) Authorization {
	return Authorization{Amount: orderTotal}
}
