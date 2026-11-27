package settlement_test

import (
	"testing"

	"example.com/shop/src/acceptance"
)

// AC-0001-09
func TestAC_0001_09_all_three_equal(t *testing.T) {
	o, p, s := acceptance.Settle([]acceptance.Line{{Price: 5, Qty: 1}, {Price: 5, Qty: 1}}, 0)
	if o != 12 || p != 12 || s != 12 {
		t.Fatalf("got %d/%d/%d, want 12/12/12", o, p, s)
	}
}

// AC-0001-08
func TestAC_0001_08_settled_amount_equals_authorized_amount(t *testing.T) {
	_, p, s := acceptance.Settle([]acceptance.Line{{Price: 105, Qty: 3}, {Price: 5, Qty: 1}}, 10)
	if p != 317 || s != 317 {
		t.Fatalf("payment=%d settlement=%d, want 317/317", p, s)
	}
}
