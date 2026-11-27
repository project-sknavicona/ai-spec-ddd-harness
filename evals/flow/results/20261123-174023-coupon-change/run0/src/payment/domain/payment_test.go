package payment

import "testing"

func approved(t *testing.T, order, want Money) {
	t.Helper()
	if got := ApprovedAmount(order); got != want {
		t.Errorf("承認額 = %d, want %d", got, want)
	}
}

// AC-0001-06
func TestAC_0001_06_approvedEqualsOrder990(t *testing.T) { approved(t, 990, 990) }

// AC-0001-07
func TestAC_0001_07_approvedEqualsOrder12(t *testing.T) { approved(t, 12, 12) }

// AC-0001-11
func TestAC_0001_11_approvedZero(t *testing.T) { approved(t, 0, 0) }

// AC-0002-06
func TestAC_0002_06_approvedEqualsOrder770(t *testing.T) { approved(t, 770, 770) }
