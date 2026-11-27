package payment_test

import (
	"testing"

	"example.com/shop/src/acceptance"
)

// AC-0001-07
func TestAC_0001_07_authorized_amount_equals_order_amount(t *testing.T) {
	o, p, _ := acceptance.Settle([]acceptance.Line{{Price: 105, Qty: 3}, {Price: 5, Qty: 1}}, 10)
	if o != 317 || p != 317 {
		t.Fatalf("order=%d payment=%d, want 317/317", o, p)
	}
}
