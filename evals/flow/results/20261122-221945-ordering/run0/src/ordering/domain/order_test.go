package domain

import (
	"errors"
	"math/big"
	"testing"
)

func yen(n int64) *big.Rat { return big.NewRat(n, 1) }

func orderWith(t *testing.T, nets ...int64) *Order {
	t.Helper()
	o := NewOrder("O-1")
	for _, n := range nets {
		o.AddLine(n)
	}
	return o
}

func mustApply(t *testing.T, o *Order, c Coupon) {
	t.Helper()
	if err := o.ApplyCoupon(c); err != nil {
		t.Fatalf("クーポンの適用に失敗: %v", err)
	}
}

func checkLines(t *testing.T, o *Order, discounts, grosses []int64, total int64) {
	t.Helper()
	got := o.Lines()
	if len(got) != len(discounts) {
		t.Fatalf("明細の数: %d", len(got))
	}
	for i, l := range got {
		if int64(l.Discount) != discounts[i] {
			t.Errorf("明細 %d の割引額 = %d, want %d", i, l.Discount, discounts[i])
		}
		if int64(l.Gross) != grosses[i] {
			t.Errorf("明細 %d の税込み額 = %d, want %d", i, l.Gross, grosses[i])
		}
	}
	if int64(o.Total()) != total {
		t.Errorf("合計 = %d, want %d", o.Total(), total)
	}
}

// AC-0001-01
func TestAC_0001_01_RateCoupon(t *testing.T) {
	o := orderWith(t, 1000)
	mustApply(t, o, NewRateCoupon("C", yen(10)))
	checkLines(t, o, []int64{100}, []int64{990}, 990)
	if o.Lines()[0].NetAfterDiscount != 900 {
		t.Errorf("割引後の税抜き額 = %d", o.Lines()[0].NetAfterDiscount)
	}
}

// AC-0001-02
func TestAC_0001_02_RateCouponRounding(t *testing.T) {
	o := orderWith(t, 335)
	mustApply(t, o, NewRateCoupon("C", yen(10)))
	checkLines(t, o, []int64{34}, []int64{331}, 331)
	if o.Lines()[0].NetAfterDiscount != 301 {
		t.Errorf("割引後の税抜き額 = %d", o.Lines()[0].NetAfterDiscount)
	}
}

// AC-0001-03
func TestAC_0001_03_FixedCouponProportional(t *testing.T) {
	o := orderWith(t, 1000, 2000)
	mustApply(t, o, NewFixedCoupon("C", yen(300)))
	checkLines(t, o, []int64{100, 200}, []int64{990, 1980}, 2970)
}

// AC-0001-04
func TestAC_0001_04_FixedCouponTwoLines(t *testing.T) {
	o := orderWith(t, 100, 200)
	mustApply(t, o, NewFixedCoupon("C", yen(100)))
	checkLines(t, o, []int64{33, 67}, []int64{74, 146}, 220)
}

// AC-0001-05
func TestAC_0001_05_FixedCouponThreeLines(t *testing.T) {
	o := orderWith(t, 100, 100, 100)
	mustApply(t, o, NewFixedCoupon("C", yen(100)))
	checkLines(t, o, []int64{33, 34, 33}, []int64{74, 73, 74}, 221)
}

// AC-0001-06
func TestAC_0001_06_FixedCouponUnevenLines(t *testing.T) {
	o := orderWith(t, 500, 1000)
	mustApply(t, o, NewFixedCoupon("C", yen(800)))
	checkLines(t, o, []int64{267, 533}, []int64{256, 514}, 770)
}

// AC-0001-07
func TestAC_0001_07_DiscountOverLine(t *testing.T) {
	o := orderWith(t, 500)
	mustApply(t, o, NewFixedCoupon("C", yen(800)))
	checkLines(t, o, []int64{500}, []int64{0}, 0)
}

// AC-0001-08
func TestAC_0001_08_DiscountOverTotal(t *testing.T) {
	o := orderWith(t, 500, 1000)
	mustApply(t, o, NewFixedCoupon("C", yen(2000)))
	checkLines(t, o, []int64{500, 1000}, []int64{0, 0}, 0)
	for _, l := range o.Lines() {
		if l.NetAfterDiscount != 0 {
			t.Errorf("割引後の額 = %d, want 0", l.NetAfterDiscount)
		}
	}
}

// AC-0001-09
func TestAC_0001_09_SecondCouponRejected(t *testing.T) {
	o := orderWith(t, 1000)
	mustApply(t, o, NewRateCoupon("C1", yen(10)))
	err := o.ApplyCoupon(NewFixedCoupon("C2", yen(300)))
	if !errors.Is(err, ErrCouponAlreadyApplied) {
		t.Fatalf("err = %v", err)
	}
	if o.Coupon().ID != "C1" || o.Total() != 990 {
		t.Errorf("最初のクーポンと金額が残っていない: %v %d", o.Coupon(), o.Total())
	}
}

// AC-0001-10
func TestAC_0001_10_ConfirmedRejectsCoupon(t *testing.T) {
	o := orderWith(t, 1000)
	if _, err := o.Confirm(); err != nil {
		t.Fatal(err)
	}
	err := o.ApplyCoupon(NewRateCoupon("C", yen(10)))
	if !errors.Is(err, ErrNotDraft) {
		t.Fatalf("err = %v", err)
	}
	if o.State() != StateConfirmed || o.Coupon() != nil || o.Total() != 1100 {
		t.Errorf("注文が変わった: %v %v %d", o.State(), o.Coupon(), o.Total())
	}
}

// AC-0001-11
func TestAC_0001_11_CancelledRejectsCoupon(t *testing.T) {
	o := orderWith(t, 1000)
	_ = o.Cancel()
	err := o.ApplyCoupon(NewRateCoupon("C", yen(10)))
	if !errors.Is(err, ErrNotDraft) {
		t.Fatalf("err = %v", err)
	}
	if o.State() != StateCancelled || o.Coupon() != nil || o.Total() != 1100 {
		t.Errorf("注文が変わった: %v %v %d", o.State(), o.Coupon(), o.Total())
	}
}

// AC-0001-12
func TestAC_0001_12_InvalidCouponRejected(t *testing.T) {
	cases := map[string]Coupon{
		"定率 0%":     NewRateCoupon("C", yen(0)),
		"定率 150%":   NewRateCoupon("C", yen(150)),
		"定額 0 円":    NewFixedCoupon("C", yen(0)),
		"定額 10.5 円": NewFixedCoupon("C", big.NewRat(21, 2)),
	}
	for name, c := range cases {
		o := orderWith(t, 1000)
		if err := o.ApplyCoupon(c); !errors.Is(err, ErrInvalidCoupon) {
			t.Errorf("%s: err = %v", name, err)
		}
		if o.Coupon() != nil || o.Total() != 1100 {
			t.Errorf("%s: 注文が変わった", name)
		}
	}
}

// AC-0001-13
func TestAC_0001_13_RecalculateWhenLinesChange(t *testing.T) {
	o := orderWith(t, 1000)
	mustApply(t, o, NewRateCoupon("C", yen(10)))
	o.AddLine(1000)
	checkLines(t, o, []int64{100, 100}, []int64{990, 990}, 1980)
}

// AC-0001-14
func TestAC_0001_14_ConfirmedAmount(t *testing.T) {
	o := orderWith(t, 1000)
	mustApply(t, o, NewRateCoupon("C", yen(10)))
	ev, err := o.Confirm()
	if err != nil {
		t.Fatal(err)
	}
	if ev.Amount != 990 {
		t.Errorf("OrderConfirmed の金額 = %d, want 990", ev.Amount)
	}
}

// AC-0001-15
func TestAC_0001_15_ConfirmedZeroAmount(t *testing.T) {
	o := orderWith(t, 500)
	mustApply(t, o, NewFixedCoupon("C", yen(800)))
	ev, err := o.Confirm()
	if err != nil {
		t.Fatal(err)
	}
	if ev.Amount != 0 {
		t.Errorf("OrderConfirmed の金額 = %d, want 0", ev.Amount)
	}
}

// AC-0001-13（定額：合計を超える状態から、明細の追加で超えない状態になる）
func TestAC_0001_13_RecalculateFixedCoupon(t *testing.T) {
	o := orderWith(t, 500)
	mustApply(t, o, NewFixedCoupon("C", yen(800)))
	checkLines(t, o, []int64{500}, []int64{0}, 0)
	o.AddLine(1000)
	checkLines(t, o, []int64{267, 533}, []int64{256, 514}, 770)
}

// AC-0001-12（境界：100% と 1 円は受理され、100% 超は拒否される）
func TestAC_0001_12_CouponBoundaries(t *testing.T) {
	ok := orderWith(t, 1000)
	mustApply(t, ok, NewRateCoupon("C", yen(100)))
	checkLines(t, ok, []int64{1000}, []int64{0}, 0)

	one := orderWith(t, 1000)
	mustApply(t, one, NewFixedCoupon("C", yen(1)))
	if one.Lines()[0].Discount != 1 {
		t.Errorf("1 円引きの割引額 = %d", one.Lines()[0].Discount)
	}

	over := orderWith(t, 1000)
	if err := over.ApplyCoupon(NewRateCoupon("C", big.NewRat(10001, 100))); !errors.Is(err, ErrInvalidCoupon) {
		t.Errorf("100.01%% の err = %v", err)
	}
}

// AC-0001-10・11（クーポンが付いた注文を確定・取消したあとも、クーポンと金額は変わらない）
func TestAC_0001_10_11_CouponedOrderKeepsCoupon(t *testing.T) {
	for name, finish := range map[string]func(*Order){
		"確定": func(o *Order) { o.Confirm() },
		"取消": func(o *Order) { _ = o.Cancel() },
	} {
		o := orderWith(t, 1000)
		mustApply(t, o, NewRateCoupon("C1", yen(10)))
		finish(o)
		if err := o.ApplyCoupon(NewRateCoupon("C2", yen(50))); !errors.Is(err, ErrNotDraft) {
			t.Errorf("%s: err = %v", name, err)
		}
		if o.Coupon().ID != "C1" || o.Total() != 990 {
			t.Errorf("%s: クーポンか金額が変わった: %v %d", name, o.Coupon(), o.Total())
		}
	}
}

// 適用後に、呼び出し側が値を書き換えても、割引は変わらない
func TestCouponValueIsCopied(t *testing.T) {
	v := yen(10)
	o := orderWith(t, 1000)
	mustApply(t, o, NewRateCoupon("C", v))
	v.SetInt64(100)
	if o.Total() != 990 {
		t.Errorf("合計 = %d, want 990", o.Total())
	}
}

// AC-0001-21
func TestAC_0001_21_InvalidLineRejected(t *testing.T) {
	o := NewOrder("O-1")
	for _, n := range []int64{0, -500} {
		if err := o.AddLine(n); !errors.Is(err, ErrInvalidLine) {
			t.Errorf("税抜き %d 円: err = %v", n, err)
		}
	}
	if len(o.Lines()) != 0 || o.Total() != 0 {
		t.Errorf("明細が増えた")
	}
	if err := o.AddLine(1); err != nil {
		t.Errorf("1 円の明細: err = %v", err)
	}
}

// AC-0001-22
func TestAC_0001_22_CancelOnlyDraft(t *testing.T) {
	confirmed := orderWith(t, 1000)
	confirmed.Confirm()
	cancelled := orderWith(t, 1000)
	if err := cancelled.Cancel(); err != nil {
		t.Fatal(err)
	}
	if err := confirmed.Cancel(); !errors.Is(err, ErrNotDraft) || confirmed.State() != StateConfirmed {
		t.Errorf("確定した注文: err = %v, state = %v", err, confirmed.State())
	}
	if err := cancelled.Cancel(); !errors.Is(err, ErrNotDraft) || cancelled.State() != StateCancelled {
		t.Errorf("取り消した注文: err = %v, state = %v", err, cancelled.State())
	}
}
