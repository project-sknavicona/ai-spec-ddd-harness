package payment

import "testing"

// AC-0001-07
func TestAC_0001_07_authorizeSameAsOrder(t *testing.T) {
	p := Authorize(208)
	if p.Status != Authorized || p.Amount != 208 {
		t.Fatalf("payment = %+v, want authorized 208", p)
	}
}

// AC-0001-08
func TestAC_0001_08_notRecomputed(t *testing.T) {
	p := Authorize(232)
	if p.Amount != 232 {
		t.Fatalf("amount = %d, want 232", p.Amount)
	}
}

func TestFailAndCancelHaveNoAmount(t *testing.T) {
	if p := Fail(); p.Status != Failed || p.Amount != 0 {
		t.Fatalf("Fail = %+v", p)
	}
	if p := Cancel(); p.Status != Cancelled || p.Amount != 0 {
		t.Fatalf("Cancel = %+v", p)
	}
}
