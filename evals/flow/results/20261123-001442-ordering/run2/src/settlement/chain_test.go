package settlement_test

import (
	"testing"

	"example.com/shop/src/order"
	"example.com/shop/src/payment"
	"example.com/shop/src/settlement"
)

// chain は、注文を確定し、確定額を決済が承認し、承認額を精算するまでを通す。
// percent が nil のときは、クーポンを適用しない。
func chain(t *testing.T, percent *float64, lines ...order.Line) (lineAmounts []order.Money, ordered order.Money, approved payment.Money, settled settlement.Money) {
	t.Helper()
	o := order.New("o-1")
	for _, l := range lines {
		if err := o.AddLine(l); err != nil {
			t.Fatal(err)
		}
	}
	if percent != nil {
		c, err := order.NewCoupon(*percent)
		if err != nil {
			t.Fatal(err)
		}
		if err := o.ApplyCoupon(c); err != nil {
			t.Fatal(err)
		}
	}
	ev, err := o.Confirm()
	if err != nil {
		t.Fatal(err)
	}
	p := payment.New()
	if err := p.Authorize(payment.Money(ev.Amount)); err != nil {
		t.Fatal(err)
	}
	s := settlement.New()
	if err := s.Settle(settlement.Money(p.Approved())); err != nil {
		t.Fatal(err)
	}
	return o.LineAmounts(), ev.Amount, p.Approved(), s.Amount()
}

func pct(v float64) *float64 { return &v }

func assertAmounts(t *testing.T, ordered order.Money, approved payment.Money, settled settlement.Money, want int) {
	t.Helper()
	if int(ordered) != want || int(approved) != want || int(settled) != want {
		t.Fatalf("(注文, 承認, 精算) = (%d, %d, %d), want すべて %d", ordered, approved, settled, want)
	}
}

// AC-0001-01
func TestAC_0001_01_Chain(t *testing.T) {
	_, o, p, s := chain(t, pct(10), order.Line{Price: 1000, Qty: 1})
	assertAmounts(t, o, p, s, 990)
}

// AC-0001-02
func TestAC_0001_02_Chain(t *testing.T) {
	_, o, p, s := chain(t, pct(50), order.Line{Price: 15, Qty: 1})
	assertAmounts(t, o, p, s, 8)
}

// AC-0001-03
func TestAC_0001_03_Chain(t *testing.T) {
	_, o, p, s := chain(t, pct(100), order.Line{Price: 1000, Qty: 1})
	assertAmounts(t, o, p, s, 0)
}

// AC-0001-05
func TestAC_0001_05_Chain(t *testing.T) {
	lines, o, p, s := chain(t, nil, order.Line{Price: 5, Qty: 1}, order.Line{Price: 5, Qty: 1})
	if len(lines) != 2 || lines[0] != 6 || lines[1] != 6 {
		t.Fatalf("明細ごとの税込み額 = %v, want [6 6]", lines)
	}
	assertAmounts(t, o, p, s, 12)
}

// AC-0001-06
func TestAC_0001_06_Chain(t *testing.T) {
	lines, o, p, s := chain(t, pct(50), order.Line{Price: 15, Qty: 1}, order.Line{Price: 15, Qty: 1})
	if len(lines) != 2 || lines[0] != 8 || lines[1] != 8 {
		t.Fatalf("明細ごとの税込み額 = %v, want [8 8]", lines)
	}
	assertAmounts(t, o, p, s, 16)
}

// AC-0001-07
func TestAC_0001_07_Chain(t *testing.T) {
	lines, o, p, s := chain(t, pct(10), order.Line{Price: 100, Qty: 3}, order.Line{Price: 200, Qty: 1})
	if len(lines) != 2 || lines[0] != 297 || lines[1] != 198 {
		t.Fatalf("明細ごとの税込み額 = %v, want [297 198]", lines)
	}
	assertAmounts(t, o, p, s, 495)
}

// AC-0001-08
func TestAC_0001_08_Chain(t *testing.T) {
	_, o, p, s := chain(t, pct(0), order.Line{Price: 1000, Qty: 1})
	assertAmounts(t, o, p, s, 1100)
}
