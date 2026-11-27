// Package domain は精算コンテキストの業務の決まりを持つ。
package domain

// Money は金額（円。小数なし）。
type Money int

// Settlement は精算の集約。
type Settlement struct {
	amount Money
}

// Settle は、決済の承認額（整数円）から精算する。会計システムの決まりで
// 1 円未満は切り捨てる（INV-0004）。承認額は整数円なので、結果は承認額と同じ。
// 切り捨ては Money が整数であることに頼っており、小数を入れる変更をしたときは
// 切り捨ての処理とテストを足すこと。「決済が承認済み」の前提は、呼び出す側が守る。
func Settle(approvedAmount Money) Settlement {
	return Settlement{amount: approvedAmount}
}

// Amount は精算額。
func (s Settlement) Amount() Money { return s.amount }
