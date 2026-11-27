package ordering

import "testing"

func amount(t *testing.T, lines []Line, pct int, want int) {
	t.Helper()
	if got := (Order{Lines: lines, DiscountPercent: pct}).TaxIncludedAmount(); got != Money(want) {
		t.Errorf("税込み額 = %d, want %d", got, want)
	}
}

// AC-0001-01
func TestAC_0001_01_discount10(t *testing.T) {
	amount(t, []Line{{Price: 1000, Qty: 1}}, 10, 990)
}

// AC-0001-02
func TestAC_0001_02_roundHalfUp(t *testing.T) {
	amount(t, []Line{{Price: 100, Qty: 3}}, 5, 314)
}

// AC-0001-03
func TestAC_0001_03_roundPerLineNoCoupon(t *testing.T) {
	amount(t, []Line{{Price: 5, Qty: 1}, {Price: 5, Qty: 1}}, 0, 12)
}

// AC-0001-04
func TestAC_0001_04_roundPerLineWithDiscount(t *testing.T) {
	amount(t, []Line{{Price: 10, Qty: 1}, {Price: 10, Qty: 1}}, 50, 12)
}

// AC-0001-05
func TestAC_0001_05_discount100(t *testing.T) {
	amount(t, []Line{{Price: 1000, Qty: 1}}, 100, 0)
}

// AC-0001-10
func TestAC_0001_10_roundDown(t *testing.T) {
	amount(t, []Line{{Price: 4, Qty: 1}}, 0, 4)
}

func amountFixed(t *testing.T, lines []Line, off int, want int) {
	t.Helper()
	if got := (Order{Lines: lines, DiscountAmount: off}).TaxIncludedAmount(); got != Money(want) {
		t.Errorf("税込み額 = %d, want %d", got, want)
	}
}

// AC-0001-13
func TestAC_0001_13_fixedSingleLine(t *testing.T) {
	amountFixed(t, []Line{{Price: 1000, Qty: 1}}, 300, 770)
}

// AC-0001-14
func TestAC_0001_14_fixedProrata(t *testing.T) {
	amountFixed(t, []Line{{Price: 1000, Qty: 1}, {Price: 500, Qty: 1}}, 300, 1320)
}

// AC-0001-15
func TestAC_0001_15_fixedRemainderToFirstOnTie(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 100, Qty: 1}, {Price: 100, Qty: 1}}, 100, 221)
}

// AC-0001-16
func TestAC_0001_16_fixedExceedsTotal(t *testing.T) {
	amountFixed(t, []Line{{Price: 500, Qty: 1}}, 800, 0)
}

// AC-0001-17
func TestAC_0001_17_fixedRemainderToLargest(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 200, Qty: 1}}, 100, 220)
}

// AC-0001-20
func TestAC_0001_20_fixedZeroTotal(t *testing.T) {
	amountFixed(t, []Line{{Price: 0, Qty: 1}}, 300, 0)
}

// AC-0001-21
func TestAC_0001_21_fixedRemainderLargestObservable(t *testing.T) {
	amountFixed(t, []Line{{Price: 1, Qty: 1}, {Price: 5, Qty: 1}}, 1, 5)
}
