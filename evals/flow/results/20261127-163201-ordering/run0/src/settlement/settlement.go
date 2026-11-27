// Package settlement は精算コンテキスト。
package settlement

// Money は金額（円、小数点以下なし）。
type Money int

// Settlement は精算（集約）。Amount は計上額。
type Settlement struct {
	Amount Money
}

// Settle は、決済の承認額（整数の円）から、精算の計上額を返す。
// 1 円未満の切り捨ては、入力が整数なので値を変えない。手数料などは差し引かない（仮置き）。
func Settle(approved Money) Money {
	return Settlement{Amount: approved}.Amount
}
