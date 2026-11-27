// Package order は注文のコンテキスト。クーポンによる割引と、明細ごとの税込み額の計算を持つ。
package order

import (
	"errors"
	"fmt"
	"strconv"
)

// Money は円（小数なし）の金額。
type Money int

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// State は注文の状態。
type State int

const (
	Draft State = iota
	Confirmed
)

// OrderConfirmed は注文の確定を知らせる公開イベント（版 1）。
type OrderConfirmed struct {
	OrderID string
	Amount  Money
}

// Order は注文の集約。
type Order struct {
	State       State
	Amount      Money
	LineAmounts []Money // 明細ごとの税込み額（丸めた後）。注文の額はこの合計
	Events      []OrderConfirmed
}

// 消費税は 10% の 1 つだけ（INV-0008）。
const (
	taxNumerator   = 110
	taxDenominator = 100
)

// Confirm は注文を確定する。coupons は適用するクーポンの割引率（パーセント）。
// 不変条件を満たさないときは、Draft のままの注文とエラーを返す。
func Confirm(lines []Line, coupons []int) (Order, error) {
	percent, err := validate(lines, coupons)
	if err != nil {
		return Order{State: Draft}, err
	}
	var total Money
	amounts := make([]Money, len(lines))
	for i, l := range lines {
		amounts[i] = lineAmount(l, percent)
		total += amounts[i]
	}
	return Order{
		State:       Confirmed,
		Amount:      total,
		LineAmounts: amounts,
		Events:      []OrderConfirmed{{Amount: total}},
	}, nil
}

func validate(lines []Line, coupons []int) (int, error) {
	if len(lines) == 0 {
		return 0, errors.New("明細は 1 件以上要る")
	}
	for _, l := range lines {
		if l.Price < 0 || l.Qty < 1 {
			return 0, fmt.Errorf("明細が不正: 単価 %d, 数量 %d", l.Price, l.Qty)
		}
	}
	if len(coupons) > 1 {
		return 0, errors.New("クーポンは 1 注文に 1 枚まで")
	}
	percent := 0
	if len(coupons) == 1 {
		percent = coupons[0]
	}
	if percent < 0 || percent > 100 {
		return 0, fmt.Errorf("割引率は 0〜100: %d", percent)
	}
	return percent, nil
}

// lineAmount は 単価 × 数量 × (1 − 割引率/100) × 1.1 を、整数演算で円未満を四捨五入した額。
// 割引後の税抜き額は丸めず、丸めるのは税込み額の 1 回だけ（POL-0001・INV-0003）。
func lineAmount(l Line, percent int) Money {
	num := int64(l.Price) * int64(l.Qty) * int64(100-percent) * taxNumerator
	den := int64(100) * taxDenominator
	return Money((2*num + den) / (2 * den)) // num ≥ 0 なので、ちょうど .5 は切り上がる
}

// ParseDiscountPercent は、割引率の文字列を整数のパーセントとして読む。小数は受け付けない。
func ParseDiscountPercent(s string) (int, error) {
	v, err := strconv.Atoi(s)
	if err != nil {
		return 0, fmt.Errorf("割引率は整数: %q", s)
	}
	return v, nil
}

// ParseQty は、数量の文字列を整数として読む。小数は受け付けない。
func ParseQty(s string) (int, error) {
	v, err := strconv.Atoi(s)
	if err != nil {
		return 0, fmt.Errorf("数量は整数: %q", s)
	}
	return v, nil
}
