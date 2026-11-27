package payment

import "testing"

func authorize(t *testing.T, amount Money) PaymentAuthorized {
	t.Helper()
	ev := Authorize("O-1", amount)
	return ev
}

// AC-0001-07
func TestAC_0001_07_承認額は990円(t *testing.T) {
	if got := authorize(t, 990).Amount; got != 990 {
		t.Errorf("承認額 = %d, want 990", got)
	}
}

// AC-0001-08
func TestAC_0001_08_承認額は12円のまま(t *testing.T) {
	if got := authorize(t, 12).Amount; got != 12 {
		t.Errorf("承認額 = %d, want 12", got)
	}
}

// AC-0001-09
func TestAC_0001_09_承認額は0円(t *testing.T) {
	if got := authorize(t, 0).Amount; got != 0 {
		t.Errorf("承認額 = %d, want 0", got)
	}
}
