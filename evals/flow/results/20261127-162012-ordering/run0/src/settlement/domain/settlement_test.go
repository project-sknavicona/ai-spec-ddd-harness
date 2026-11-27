package domain

import "testing"

// AC-0001-07
func TestAC_0001_07_SettleEqualsApproved(t *testing.T) {
	s := Settle(12)
	if got := s.Amount(); got != 12 {
		t.Fatalf("got %d, want 12", got)
	}
}
