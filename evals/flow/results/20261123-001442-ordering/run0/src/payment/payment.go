// Package payment は決済のコンテキスト。
package payment

// Money は円（整数、小数なし）。決済では、税込みの合計を四捨五入する。
type Money int

// Payment は決済の集約。Approved は承認額。
type Payment struct {
	Approved Money
}

// Authorize は、注文が確定した税込みの合計（整数円）を受け取り、そのまま承認額にする。
// 聞いた決まり（税込みの合計を四捨五入する）は、受け取るのが整数円である限り値を変えないので、
// 今は丸める処理を持たない。端数を受け取るようになったら、ここで丸める。
func Authorize(orderTotal Money) Money {
	return Payment{Approved: orderTotal}.Approved
}
