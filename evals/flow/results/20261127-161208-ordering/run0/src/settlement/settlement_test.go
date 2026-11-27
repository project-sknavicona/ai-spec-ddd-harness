package settlement

import "testing"

func Test_settled_amount_equals_authorized_amount(t *testing.T) {
	s, ev := Settle("o1", 317)
	if s.Amount != 317 || ev.Amount != 317 {
		t.Fatalf("got %d/%d, want 317", s.Amount, ev.Amount)
	}
}
