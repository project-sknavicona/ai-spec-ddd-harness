// Package settlement は精算のコンテキスト。承認額（整数の円）をそのまま計上する。
package settlement

import "example.com/shop/src/payment"

// Money は円（小数なし）の金額。
type Money int

// Settlement は精算の集約。1 注文ごとに 1 件。
type Settlement struct {
	Amount Money
}

// Record は、決済が承認されたときだけ精算を計上する（INV-0005・INV-0006）。
// 承認額は整数の円なので、1 円未満を切り捨てても値は変わらず、計算し直さない。
// 承認されていない（失敗・取消）ときは記録を作らず、ok は false。
func Record(p payment.Payment) (s Settlement, ok bool) {
	if p.Status != payment.Authorized {
		return Settlement{}, false
	}
	return Settlement{Amount: Money(p.Amount)}, true
}
