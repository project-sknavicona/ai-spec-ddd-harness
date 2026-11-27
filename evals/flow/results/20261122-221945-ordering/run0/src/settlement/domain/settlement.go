// Package domain は精算（settlement）の集約を持つ。
package domain

import "errors"

// Money は円の金額。
type Money int64

// Origin は承認の由来。
type Origin string

const (
	OriginAuthorized  Origin = "authorized"
	OriginNotRequired Origin = "not_required"
)

var ErrNotAuthorized = errors.New("承認済みでも承認不要でもない決済は精算できない")

// Authorization は、決済の承認（承認不要の 0 円を含む）の知らせ。
// 精算は決済の PaymentAuthorized だけを起点にする（POL-0201）。
type Authorization struct {
	OrderID string
	Amount  Money
	Kind    Origin
}

type Settlement struct {
	OrderID string
	Amount  Money  // 承認額と同じ（INV-0201）。整数の円なので、端数の切り捨ては起きない
	Origin  Origin // 承認の由来
}

// Settle は、承認済みか承認不要の決済についてだけ精算する（INV-0201）。
func Settle(a Authorization) (Settlement, error) {
	if a.Kind != OriginAuthorized && a.Kind != OriginNotRequired {
		return Settlement{}, ErrNotAuthorized
	}
	return Settlement{OrderID: a.OrderID, Amount: a.Amount, Origin: a.Kind}, nil
}
