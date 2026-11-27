// Package settlement は精算のコンテキスト。
package settlement

// Money は円（整数、小数なし）。精算では、合計の 1 円未満を切り捨てる。
type Money int

// Settlement は精算の集約。Amount は精算額。
type Settlement struct {
	Amount Money
}

// Settle は、決済の承認額（整数円）を受け取り、そのまま精算額にする。
// 聞いた決まり（合計の 1 円未満を切り捨てる）は、受け取るのが整数円である限り値を変えないので、
// 今は切り捨てる処理を持たない。端数を受け取るようになったら、ここで切り捨てる。
func Settle(approved Money) Money {
	return Settlement{Amount: approved}.Amount
}
