package settlement

import "testing"

func settled(t *testing.T, approved, want Money) {
	t.Helper()
	if got := SettledAmount(approved); got != want {
		t.Errorf("精算額 = %d, want %d", got, want)
	}
}

// AC-0001-08
func TestAC_0001_08_settledEqualsApproved990(t *testing.T) { settled(t, 990, 990) }

// AC-0001-09
func TestAC_0001_09_settledEqualsApproved12(t *testing.T) { settled(t, 12, 12) }

// AC-0001-12
func TestAC_0001_12_settledZero(t *testing.T) { settled(t, 0, 0) }

// AC-0001-19
func TestAC_0001_19_settledEqualsApproved770(t *testing.T) {
	if got := SettledAmount(770); got != 770 {
		t.Errorf("精算額 = %d, want 770", got)
	}
}
