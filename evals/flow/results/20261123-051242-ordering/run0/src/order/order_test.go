package order

import "testing"

func confirmAmount(t *testing.T, lines []Line, coupons []int) Money {
	t.Helper()
	o, err := Confirm(lines, coupons)
	if err != nil {
		t.Fatalf("Confirm: %v", err)
	}
	if o.State != Confirmed {
		t.Fatalf("state = %v, want Confirmed", o.State)
	}
	return o.Amount
}

func assertNotConfirmed(t *testing.T, lines []Line, coupons []int) {
	t.Helper()
	o, err := Confirm(lines, coupons)
	if err == nil {
		t.Fatalf("Confirm succeeded, want error")
	}
	if o.State != Draft || len(o.Events) != 0 {
		t.Fatalf("order = %+v, want Draft with no events", o)
	}
}

// AC-0001-01
func TestAC_0001_01_discount10(t *testing.T) {
	if got := confirmAmount(t, []Line{{1000, 1}}, []int{10}); got != 990 {
		t.Fatalf("got %d, want 990", got)
	}
}

// AC-0001-02
func TestAC_0001_02_exactHalfRoundsUp(t *testing.T) {
	if got := confirmAmount(t, []Line{{5, 1}}, nil); got != 6 {
		t.Fatalf("got %d, want 6", got)
	}
}

// AC-0001-03
func TestAC_0001_03_roundPerLine(t *testing.T) {
	if got := confirmAmount(t, []Line{{105, 1}, {105, 1}}, nil); got != 232 {
		t.Fatalf("got %d, want 232", got)
	}
}

// AC-0001-04
func TestAC_0001_04_discountedNetNotRounded(t *testing.T) {
	if got := confirmAmount(t, []Line{{105, 1}}, []int{10}); got != 104 {
		t.Fatalf("got %d, want 104", got)
	}
}

// AC-0001-05
func TestAC_0001_05_discount100(t *testing.T) {
	if got := confirmAmount(t, []Line{{1000, 3}}, []int{100}); got != 0 {
		t.Fatalf("got %d, want 0", got)
	}
}

// AC-0001-06
func TestAC_0001_06_multiLineQty(t *testing.T) {
	o, err := Confirm([]Line{{333, 3}, {105, 2}}, []int{15})
	if err != nil {
		t.Fatal(err)
	}
	if len(o.LineAmounts) != 2 || o.LineAmounts[0] != 934 || o.LineAmounts[1] != 196 {
		t.Fatalf("line amounts = %v, want [934 196]", o.LineAmounts)
	}
	if o.Amount != 1130 {
		t.Fatalf("got %d, want 1130", o.Amount)
	}
}

// AC-0001-14
func TestAC_0001_14_discount101(t *testing.T) {
	assertNotConfirmed(t, []Line{{1000, 1}}, []int{101})
}

// AC-0001-15
func TestAC_0001_15_discountNegative(t *testing.T) {
	assertNotConfirmed(t, []Line{{1000, 1}}, []int{-1})
}

// AC-0001-16
func TestAC_0001_16_discountNotInteger(t *testing.T) {
	if _, err := ParseDiscountPercent("12.5"); err == nil {
		t.Fatalf("ParseDiscountPercent(12.5) succeeded, want error")
	}
	if got, err := ParseDiscountPercent("12"); err != nil || got != 12 {
		t.Fatalf("ParseDiscountPercent(12) = %d, %v", got, err)
	}
}

// AC-0001-17
func TestAC_0001_17_discount0Boundary(t *testing.T) {
	if got := confirmAmount(t, []Line{{1000, 1}}, []int{0}); got != 1100 {
		t.Fatalf("got %d, want 1100", got)
	}
}

// AC-0001-18
func TestAC_0001_18_noLines(t *testing.T) {
	assertNotConfirmed(t, nil, nil)
}

// AC-0001-19
func TestAC_0001_19_twoCoupons(t *testing.T) {
	assertNotConfirmed(t, []Line{{1000, 1}}, []int{10, 10})
}

// AC-0001-20
func TestAC_0001_20_invalidLine(t *testing.T) {
	assertNotConfirmed(t, []Line{{-1, 1}}, nil)
	assertNotConfirmed(t, []Line{{100, 0}}, nil)
	if _, err := ParseQty("1.5"); err == nil {
		t.Fatalf("ParseQty(1.5) succeeded, want error")
	}
}

func TestConfirmedEmitsOrderConfirmed(t *testing.T) {
	o, _ := Confirm([]Line{{1000, 1}}, nil)
	if len(o.Events) != 1 || o.Events[0].Amount != 1100 {
		t.Fatalf("events = %+v", o.Events)
	}
}
