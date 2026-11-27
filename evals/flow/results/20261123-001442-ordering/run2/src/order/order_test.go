package order

import "testing"

func confirmed(t *testing.T, o *Order) OrderConfirmed {
	t.Helper()
	ev, err := o.Confirm()
	if err != nil {
		t.Fatalf("Confirm: %v", err)
	}
	return ev
}

func couponOrder(t *testing.T, percent float64, lines ...Line) *Order {
	t.Helper()
	o := New("o-1")
	for _, l := range lines {
		if err := o.AddLine(l); err != nil {
			t.Fatal(err)
		}
	}
	c, err := NewCoupon(percent)
	if err != nil {
		t.Fatalf("NewCoupon(%v): %v", percent, err)
	}
	if err := o.ApplyCoupon(c); err != nil {
		t.Fatalf("ApplyCoupon: %v", err)
	}
	return o
}

// AC-0001-01
func TestAC_0001_01_Discount10Percent(t *testing.T) {
	o := couponOrder(t, 10, Line{Price: 1000, Qty: 1})
	if got := confirmed(t, o).Amount; got != 990 {
		t.Fatalf("amount = %d, want 990", got)
	}
}

// AC-0001-02
func TestAC_0001_02_DiscountIsNotRounded(t *testing.T) {
	o := couponOrder(t, 50, Line{Price: 15, Qty: 1})
	if got := confirmed(t, o).Amount; got != 8 {
		t.Fatalf("amount = %d, want 8", got)
	}
}

// AC-0001-03
func TestAC_0001_03_Discount100Percent(t *testing.T) {
	o := couponOrder(t, 100, Line{Price: 1000, Qty: 1})
	if got := confirmed(t, o).Amount; got != 0 {
		t.Fatalf("amount = %d, want 0", got)
	}
}

// AC-0001-04
func TestAC_0001_04_RateOver100Rejected(t *testing.T) {
	assertRejectedThenConfirmableWithoutCoupon(t, 101)
}

// AC-0001-05
func TestAC_0001_05_RoundPerLineThenSum(t *testing.T) {
	o := New("o-1")
	_ = o.AddLine(Line{Price: 5, Qty: 1})
	_ = o.AddLine(Line{Price: 5, Qty: 1})
	if got := confirmed(t, o).Amount; got != 12 {
		t.Fatalf("amount = %d, want 12", got)
	}
}

// AC-0001-06
func TestAC_0001_06_RoundPerLineWithCoupon(t *testing.T) {
	o := couponOrder(t, 50, Line{Price: 15, Qty: 1}, Line{Price: 15, Qty: 1})
	if got := confirmed(t, o).Amount; got != 16 {
		t.Fatalf("amount = %d, want 16", got)
	}
}

// AC-0001-07
func TestAC_0001_07_MultipleLinesAndQuantity(t *testing.T) {
	o := couponOrder(t, 10, Line{Price: 100, Qty: 3}, Line{Price: 200, Qty: 1})
	if got := confirmed(t, o).Amount; got != 495 {
		t.Fatalf("amount = %d, want 495", got)
	}
}

// AC-0001-08
func TestAC_0001_08_ZeroPercentCoupon(t *testing.T) {
	o := couponOrder(t, 0, Line{Price: 1000, Qty: 1})
	if got := confirmed(t, o).Amount; got != 1100 {
		t.Fatalf("amount = %d, want 1100", got)
	}
}

// AC-0001-09
func TestAC_0001_09_NegativeRateRejected(t *testing.T) {
	assertRejectedThenConfirmableWithoutCoupon(t, -1)
}

// AC-0001-10
func TestAC_0001_10_FractionalRateRejected(t *testing.T) {
	assertRejectedThenConfirmableWithoutCoupon(t, 10.5)
}

func assertRejectedThenConfirmableWithoutCoupon(t *testing.T, percent float64) {
	t.Helper()
	o := New("o-1")
	_ = o.AddLine(Line{Price: 1000, Qty: 1})
	c, err := NewCoupon(percent)
	if err == nil {
		err = o.ApplyCoupon(c)
	}
	if err == nil {
		t.Fatalf("rate %v was accepted", percent)
	}
	if o.State() != Draft {
		t.Fatalf("state = %v, want draft", o.State())
	}
	if got := confirmed(t, o).Amount; got != 1100 {
		t.Fatalf("amount without coupon = %d, want 1100", got)
	}
}

// AC-0001-11
func TestAC_0001_11_SecondCouponRejected(t *testing.T) {
	o := couponOrder(t, 10, Line{Price: 1000, Qty: 1})
	c, _ := NewCoupon(50)
	if err := o.ApplyCoupon(c); err == nil {
		t.Fatal("second coupon was accepted")
	}
	if got := confirmed(t, o).Amount; got != 990 {
		t.Fatalf("amount = %d, want 990 (10%% kept)", got)
	}
}

// AC-0001-12
func TestAC_0001_12_ConfirmedOrderIsImmutable(t *testing.T) {
	o := New("o-1")
	_ = o.AddLine(Line{Price: 1000, Qty: 1})
	ev := confirmed(t, o)
	c, _ := NewCoupon(10)
	if err := o.ApplyCoupon(c); err == nil {
		t.Fatal("coupon applied after confirm")
	}
	if err := o.AddLine(Line{Price: 1, Qty: 1}); err == nil {
		t.Fatal("line added after confirm")
	}
	if got := o.Amount(); got != ev.Amount {
		t.Fatalf("amount changed: %d -> %d", ev.Amount, got)
	}
}

// AC-0001-13
func TestAC_0001_13_NegativePriceRejected(t *testing.T) {
	o := New("o-1")
	if err := o.AddLine(Line{Price: -1, Qty: 1}); err == nil {
		t.Fatal("negative price was accepted")
	}
	if n := len(o.LineAmounts()); n != 0 {
		t.Fatalf("lines = %d, want 0", n)
	}
}

// AC-0001-14
func TestAC_0001_14_ZeroQuantityRejected(t *testing.T) {
	o := New("o-1")
	if err := o.AddLine(Line{Price: 100, Qty: 0}); err == nil {
		t.Fatal("zero quantity was accepted")
	}
	if n := len(o.LineAmounts()); n != 0 {
		t.Fatalf("lines = %d, want 0", n)
	}
}

// AC-0001-15
func TestAC_0001_15_EmptyOrderCannotBeConfirmed(t *testing.T) {
	o := New("o-1")
	if _, err := o.Confirm(); err == nil {
		t.Fatal("empty order was confirmed")
	}
	if o.State() != Draft {
		t.Fatalf("state = %v, want draft", o.State())
	}
}

// AC-0001-16
func TestAC_0001_16_ZeroPriceAccepted(t *testing.T) {
	o := New("o-1")
	if err := o.AddLine(Line{Price: 0, Qty: 1}); err != nil {
		t.Fatalf("AddLine: %v", err)
	}
	if got := confirmed(t, o).Amount; got != 0 {
		t.Fatalf("amount = %d, want 0", got)
	}
}
