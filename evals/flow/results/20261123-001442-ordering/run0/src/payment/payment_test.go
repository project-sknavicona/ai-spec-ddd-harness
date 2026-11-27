package payment

import "testing"

// AC-0001-06
func TestAC_0001_06_承認額は注文の合計と同じ(t *testing.T) {
	if got := Authorize(704); got != 704 {
		t.Fatalf("got %d, want 704", got)
	}
}
