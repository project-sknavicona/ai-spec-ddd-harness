package domain

import "testing"

func confirmed(t *testing.T, lines []Line, discount int) *Order {
	t.Helper()
	o := NewOrder(lines, discount)
	if err := o.Confirm(); err != nil {
		t.Fatalf("Confirm: %v", err)
	}
	return o
}

// AC-0001-01
func TestAC_0001_01_DiscountBeforeTax(t *testing.T) {
	o := confirmed(t, []Line{{Price: 1000, Qty: 1}}, 10)
	if got := o.TaxIncluded(); got != 990 {
		t.Fatalf("got %d, want 990", got)
	}
}

// AC-0001-02
func TestAC_0001_02_HalfUp(t *testing.T) {
	o := confirmed(t, []Line{{Price: 5, Qty: 1}}, 0)
	if got := o.TaxIncluded(); got != 6 {
		t.Fatalf("got %d, want 6", got)
	}
}

// AC-0001-03
func TestAC_0001_03_Quantity(t *testing.T) {
	o := confirmed(t, []Line{{Price: 333, Qty: 3}}, 0)
	if got := o.TaxIncluded(); got != 1099 {
		t.Fatalf("got %d, want 1099", got)
	}
}

// AC-0001-04
func TestAC_0001_04_RoundPerLine(t *testing.T) {
	o := confirmed(t, []Line{{Price: 50, Qty: 1}, {Price: 50, Qty: 1}}, 10)
	if got := o.TaxIncluded(); got != 100 {
		t.Fatalf("got %d, want 100", got)
	}
}

// AC-0001-05
func TestAC_0001_05_Discount99(t *testing.T) {
	o := confirmed(t, []Line{{Price: 1000, Qty: 1}}, 99)
	if got := o.TaxIncluded(); got != 11 {
		t.Fatalf("got %d, want 11", got)
	}
}

func rejected(t *testing.T, discount int) {
	t.Helper()
	o := NewOrder([]Line{{Price: 1000, Qty: 1}}, discount)
	if err := o.Confirm(); err == nil {
		t.Fatalf("discount %d: Confirm succeeded, want error", discount)
	}
	if o.State() != Draft {
		t.Fatalf("discount %d: state = %v, want draft", discount, o.State())
	}
}

// AC-0001-08
func TestAC_0001_08_Reject100(t *testing.T) { rejected(t, 100) }

// AC-0001-09
func TestAC_0001_09_RejectNegative(t *testing.T) { rejected(t, -1) }

// AC-0001-10
func TestAC_0001_10_RejectOver100(t *testing.T) { rejected(t, 101) }
