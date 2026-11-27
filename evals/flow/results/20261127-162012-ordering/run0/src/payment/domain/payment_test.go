package domain

import "testing"

// AC-0001-06
func TestAC_0001_06_NoReRounding(t *testing.T) {
	p := Authorize(12)
	if got := p.Amount(); got != 12 {
		t.Fatalf("got %d, want 12", got)
	}
}
