package settlement

import "testing"

// AC-0001-09
func TestAC_0001_09_精算額は承認額と同じ(t *testing.T) {
	if got := Settle(12); got != 12 {
		t.Fatalf("got %d, want 12", got)
	}
}
