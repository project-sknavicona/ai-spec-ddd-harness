package settlement

import (
	"testing"

	"example.com/shop/src/order"
	"example.com/shop/src/payment"
)

func confirmedOrderAmount(t *testing.T, lines []order.Line, coupons []int) payment.Money {
	t.Helper()
	o, err := order.Confirm(lines, coupons)
	if err != nil || o.State != order.Confirmed {
		t.Fatalf("Confirm: %+v, %v", o, err)
	}
	return payment.Money(o.Amount)
}

// AC-0001-09
func TestAC_0001_09_recordSameAmount(t *testing.T) {
	amount := confirmedOrderAmount(t, []order.Line{{Price: 105, Qty: 1}, {Price: 105, Qty: 1}}, []int{10})
	p := payment.Authorize(amount)
	s, ok := Record(p)
	if !ok || s.Amount != 208 || Money(p.Amount) != s.Amount || Money(amount) != s.Amount {
		t.Fatalf("order %d, payment %d, settlement %+v (ok=%v); want all 208", amount, p.Amount, s, ok)
	}
}

// AC-0001-10
func TestAC_0001_10_amount232(t *testing.T) {
	amount := confirmedOrderAmount(t, []order.Line{{Price: 105, Qty: 1}, {Price: 105, Qty: 1}}, nil)
	p := payment.Authorize(amount)
	s, ok := Record(p)
	if !ok || amount != 232 || p.Amount != 232 || s.Amount != 232 {
		t.Fatalf("order %d, payment %d, settlement %+v (ok=%v); want all 232", amount, p.Amount, s, ok)
	}
}

// AC-0001-11
func TestAC_0001_11_notRecomputed(t *testing.T) {
	s, ok := Record(payment.Authorize(232)) // 承認額をスタブで渡す
	if !ok || s.Amount != 232 {
		t.Fatalf("got %+v, %v; want 232", s, ok)
	}
}

// AC-0001-12
func TestAC_0001_12_failedNoRecord(t *testing.T) {
	_ = confirmedOrderAmount(t, []order.Line{{Price: 1000, Qty: 1}}, nil) // 注文は確定している
	if _, ok := Record(payment.Fail()); ok {
		t.Fatalf("record created for failed payment")
	}
}

// AC-0001-13
func TestAC_0001_13_cancelledNoRecord(t *testing.T) {
	_ = confirmedOrderAmount(t, []order.Line{{Price: 1000, Qty: 1}}, nil) // 注文は確定している
	if _, ok := Record(payment.Cancel()); ok {
		t.Fatalf("record created for cancelled payment")
	}
}
