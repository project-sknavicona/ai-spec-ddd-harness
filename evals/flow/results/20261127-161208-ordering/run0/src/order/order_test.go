package order

import "testing"

func total(d int, lines ...Line) Money {
	return Order{Lines: lines, DiscountPercent: d}.Confirm("o1").Amount
}

// AC-0001-01
func TestAC_0001_01_discount_before_tax(t *testing.T) {
	if got := total(10, Line{1000, 1}); got != 990 {
		t.Fatalf("got %d, want 990", got)
	}
}

// AC-0001-02
func TestAC_0001_02_full_discount(t *testing.T) {
	if got := total(100, Line{1000, 1}); got != 0 {
		t.Fatalf("got %d, want 0", got)
	}
}

// AC-0001-03
func TestAC_0001_03_no_coupon(t *testing.T) {
	if got := total(0, Line{1000, 1}); got != 1100 {
		t.Fatalf("got %d, want 1100", got)
	}
}

// AC-0001-04
func TestAC_0001_04_round_half_up(t *testing.T) {
	if got := total(10, Line{105, 3}); got != 312 {
		t.Fatalf("got %d, want 312", got)
	}
}

// AC-0001-05
func TestAC_0001_05_round_per_line(t *testing.T) {
	if got := total(0, Line{5, 1}, Line{5, 1}); got != 12 {
		t.Fatalf("got %d, want 12", got)
	}
}

// AC-0001-06
func TestAC_0001_06_sum_of_rounded_lines(t *testing.T) {
	if got := total(10, Line{105, 3}, Line{5, 1}); got != 317 {
		t.Fatalf("got %d, want 317", got)
	}
}
