// Package flow は、値の規約の計算と、流れ・道のつなぎ合わせ、反例の探索を持つ（03 の「通しのずれ・経路のずれの検査のしかた」）。
package flow

import (
	"fmt"
	"strconv"
	"strings"
)

// Amount は金額の固定小数点の表現。1 は 0.0001（小数第 4 位）を表す。
// 浮動小数点を使わないのは、端数の境目（ちょうど .5 など）を誤差なく扱うため。
type Amount int64

// Precision は Amount が表せる小数の桁数。
const Precision = 4

const one Amount = 10000 // 1.0

// Epsilon は、Amount が表せる最小の差（0.0001）。
const Epsilon Amount = 1

// FromCents は、1/100 単位の整数から金額を作る。
func FromCents(c int64) Amount { return Amount(c * 100) }

// FromFloat は、小数第 4 位までの数から金額を作る（設定値の読み込み用）。
func FromFloat(f float64) Amount {
	if f >= 0 {
		return Amount(f*float64(one) + 0.5)
	}
	return Amount(f*float64(one) - 0.5)
}

// Float は、JSON に出すための値。小数第 4 位までなので、誤差なく表せる範囲で使う。
func (a Amount) Float() float64 {
	v, _ := strconv.ParseFloat(a.String(), 64)
	return v
}

// String は、末尾の 0 を除いた 10 進の表記。
func (a Amount) String() string {
	neg := a < 0
	if neg {
		a = -a
	}
	s := fmt.Sprintf("%d.%04d", int64(a/one), int64(a%one))
	s = strings.TrimRight(strings.TrimRight(s, "0"), ".")
	if neg {
		return "-" + s
	}
	return s
}

// 端数処理の種類（閉じた語彙）。
const (
	HalfUp   = "half_up"   // 四捨五入（.5 は 0 から遠い方へ）
	HalfEven = "half_even" // 偶数への丸め（.5 は偶数の方へ）
	Floor    = "floor"     // 小さい方へ
	Ceil     = "ceil"      // 大きい方へ
	Truncate = "truncate"  // 0 の方へ（切り捨て）
)

// RoundingModes は、計算できる端数処理の一覧。
var RoundingModes = []string{HalfUp, HalfEven, Floor, Ceil, Truncate}

// Round は、小数第 scale 位に丸める。scale は 0〜Precision。
func Round(a Amount, scale int, mode string) Amount {
	q := Amount(1)
	for i := 0; i < Precision-scale; i++ {
		q *= 10
	}
	if q == 1 {
		return a
	}
	quo, rem := a/q, a%q // Go の除算は 0 の方へ切り捨てる
	if rem == 0 {
		return a
	}
	neg := a < 0
	absRem := rem
	if neg {
		absRem = -rem
	}
	var up bool // 絶対値を大きくする方へ動かすか
	switch mode {
	case Truncate:
		up = false
	case Floor:
		up = neg
	case Ceil:
		up = !neg
	case HalfUp:
		up = absRem*2 >= q
	case HalfEven:
		switch {
		case absRem*2 > q:
			up = true
		case absRem*2 < q:
			up = false
		default:
			up = quo%2 != 0
		}
	}
	if up {
		if neg {
			quo--
		} else {
			quo++
		}
	}
	return quo * q
}
