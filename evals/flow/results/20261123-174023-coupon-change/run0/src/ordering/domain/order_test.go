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

func amountFixed(t *testing.T, lines []Line, fixed int, want int) {
	t.Helper()
	if got := (Order{Lines: lines, DiscountAmount: fixed}).TaxIncludedAmount(); got != Money(want) {
		t.Errorf("税込み額 = %d, want %d", got, want)
	}
}

// AC-0002-01
func TestAC_0002_01_fixed300(t *testing.T) {
	amountFixed(t, []Line{{Price: 1000, Qty: 1}}, 300, 770)
}

// AC-0002-02
func TestAC_0002_02_fixedAllocatedByRatio(t *testing.T) {
	amountFixed(t, []Line{{Price: 600, Qty: 1}, {Price: 400, Qty: 1}}, 300, 770)
}

// AC-0002-03
func TestAC_0002_03_fixedRemainderToFirstOnTie(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 100, Qty: 1}, {Price: 100, Qty: 1}}, 100, 221)
}

// AC-0002-04
func TestAC_0002_04_fixedRemainderToLargest(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 300, Qty: 1}}, 10, 429)
}

// AC-0002-05
func TestAC_0002_05_fixedOverTotalIsZero(t *testing.T) {
	amountFixed(t, []Line{{Price: 200, Qty: 1}}, 300, 0)
}

// AC-0002-02〜04 の補助。例の値が、配分の規則の取り違えを区別できないため、区別できる値を足す。
// （同額の明細への余りの先後は、同額なら合計が変わらないので、合計では区別できない。）

// 余りは先の明細ではなく、税抜き額が最も大きい明細に足す。
func TestFixedRemainderGoesToLargestNotFirst(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 300, Qty: 1}}, 7, 432)
}

// 余りは捨てず、足す。
func TestFixedRemainderIsNotDropped(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 300, Qty: 1}}, 1, 439)
}

// 最高額の 1 件だけに引くのではなく、比で配る。
func TestFixedIsAllocatedByRatioNotOnlyLargest(t *testing.T) {
	amountFixed(t, []Line{{Price: 100, Qty: 1}, {Price: 300, Qty: 1}}, 6, 434)
}
