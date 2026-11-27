package payment

import "testing"

func Test_authorized_amount_equals_order_amount(t *testing.T) {
	a, ev := Authorize("o1", 317)
	if a.Amount != 317 || ev.Amount != 317 {
		t.Fatalf("got %d/%d, want 317", a.Amount, ev.Amount)
	}
}
