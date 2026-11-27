package settlement

import "testing"

// AC-0001-10
func TestAC_0001_10_精算額は990円(t *testing.T) {
	if got := Settle("O-1", 990).Amount; got != 990 {
		t.Errorf("精算額 = %d, want 990", got)
	}
}

// AC-0001-11
func TestAC_0001_11_精算額は12円のまま(t *testing.T) {
	if got := Settle("O-1", 12).Amount; got != 12 {
		t.Errorf("精算額 = %d, want 12", got)
	}
}

// AC-0001-12
func TestAC_0001_12_精算額は0円(t *testing.T) {
	if got := Settle("O-1", 0).Amount; got != 0 {
		t.Errorf("精算額 = %d, want 0", got)
	}
}
