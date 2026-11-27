package acceptance

import "testing"

func assertAll(t *testing.T, lines []Line, d, want int) {
	t.Helper()
	o, p, s := Settle(lines, d)
	if o != want || p != want || s != want {
		t.Errorf("Settle(%v, %d) = %d, %d, %d; want all %d", lines, d, o, p, s, want)
	}
}

// AC-0001-06
func TestAC_0001_06_multiLineQty(t *testing.T) {
	assertAll(t, []Line{{333, 3}, {105, 2}}, 15, 1130)
}

// AC-0001-07
func TestAC_0001_07_paymentSameAsOrder(t *testing.T) {
	assertAll(t, []Line{{105, 1}, {105, 1}}, 10, 208)
}

// AC-0001-09
func TestAC_0001_09_settlementSameAsOrder(t *testing.T) {
	assertAll(t, []Line{{105, 1}, {105, 1}}, 10, 208)
}

// AC-0001-10
func TestAC_0001_10_noCoupon232(t *testing.T) {
	assertAll(t, []Line{{105, 1}, {105, 1}}, 0, 232)
}

// AC-0001-05
func TestAC_0001_05_discount100(t *testing.T) {
	assertAll(t, []Line{{1000, 3}}, 100, 0)
}
