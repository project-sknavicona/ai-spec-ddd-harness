package settlement

// Money は円（整数）の金額。
type Money int

// Settlement は精算。
type Settlement struct {
	OrderID string
	Amount  Money
}

// Settled は精算の通知。
type Settled struct {
	OrderID string
	Amount  Money
}

// Settle は、決済の承認額をそのまま精算額とする。手数料などは差し引かない。
func Settle(orderID string, authorizedAmount Money) (Settlement, Settled) {
	s := Settlement{OrderID: orderID, Amount: authorizedAmount}
	return s, Settled{OrderID: s.OrderID, Amount: s.Amount}
}
