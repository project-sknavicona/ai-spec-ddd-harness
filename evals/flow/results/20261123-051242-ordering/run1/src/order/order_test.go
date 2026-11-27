package order

import "testing"

// confirm は、明細と割引率の組から、注文を確定する補助。
func confirm(t *testing.T, lines []Line, discount float64) (*Order, OrderConfirmed, error) {
	t.Helper()
	o := NewOrder(lines)
	if discount != 0 {
		if err := o.ApplyCoupon(Coupon{DiscountPercent: DiscountRate(discount)}); err != nil {
			return o, OrderConfirmed{}, err
		}
	}
	ev, err := o.Confirm("O-1")
	return o, ev, err
}

func mustConfirm(t *testing.T, lines []Line, discount float64) OrderConfirmed {
	t.Helper()
	_, ev, err := confirm(t, lines, discount)
	if err != nil {
		t.Fatalf("確定できるはずが、エラー: %v", err)
	}
	return ev
}

func expectRejected(t *testing.T, o *Order, ev OrderConfirmed, err error) {
	t.Helper()
	if err == nil {
		t.Fatalf("エラーになるはずが、通った")
	}
	if ev != (OrderConfirmed{}) {
		t.Errorf("OrderConfirmed が発行された: %+v", ev)
	}
	if o != nil {
		if o.State() == Confirmed {
			t.Errorf("注文が確定済みになっている")
		}
		if o.Amount() != 0 {
			t.Errorf("税込み額が決まっている: %d", o.Amount())
		}
	}
}

// AC-0001-01
func TestAC_0001_01_割引10パーセントで990円(t *testing.T) {
	ev := mustConfirm(t, []Line{{1000, 1}}, 10)
	if ev.Amount != 990 {
		t.Errorf("税込み額 = %d, want 990", ev.Amount)
	}
}

// AC-0001-02
func TestAC_0001_02_313点5は314円(t *testing.T) {
	ev := mustConfirm(t, []Line{{100, 3}}, 5)
	if ev.Amount != 314 {
		t.Errorf("税込み額 = %d, want 314", ev.Amount)
	}
}

// AC-0001-03
func TestAC_0001_03_明細ごとに丸めて12円(t *testing.T) {
	ev := mustConfirm(t, []Line{{5, 1}, {5, 1}}, 0)
	if ev.Amount != 12 {
		t.Errorf("税込み額 = %d, want 12", ev.Amount)
	}
}

// AC-0001-04
func TestAC_0001_04_二明細で995円(t *testing.T) {
	ev := mustConfirm(t, []Line{{1000, 1}, {5, 1}}, 10)
	if ev.Amount != 995 {
		t.Errorf("税込み額 = %d, want 995", ev.Amount)
	}
}

// AC-0001-05
func TestAC_0001_05_割引100パーセントで0円(t *testing.T) {
	ev := mustConfirm(t, []Line{{1000, 1}}, 100)
	if ev.Amount != 0 {
		t.Errorf("税込み額 = %d, want 0", ev.Amount)
	}
}

// AC-0001-06
func TestAC_0001_06_クーポン無しで1100円(t *testing.T) {
	ev := mustConfirm(t, []Line{{1000, 1}}, 0)
	if ev.Amount != 1100 {
		t.Errorf("税込み額 = %d, want 1100", ev.Amount)
	}
}

// AC-0001-14
func TestAC_0001_14_割引率101は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 1}}, 101)
	expectRejected(t, o, ev, err)
}

// AC-0001-15
func TestAC_0001_15_割引率マイナス1は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 1}}, -1)
	expectRejected(t, o, ev, err)
}

// AC-0001-16
func TestAC_0001_16_割引率5点5は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 1}}, 5.5)
	expectRejected(t, o, ev, err)
}

// AC-0001-17
func TestAC_0001_17_割引率0は受け付ける(t *testing.T) {
	// 割引率 0 のクーポンを付けても、受け付けられる
	o := NewOrder([]Line{{1000, 1}})
	if err := o.ApplyCoupon(Coupon{DiscountPercent: 0}); err != nil {
		t.Fatal(err)
	}
	ev, err := o.Confirm("O-1")
	if err != nil || ev.Amount != 1100 {
		t.Errorf("amount=%d err=%v, want 1100 nil", ev.Amount, err)
	}
}

// AC-0001-18
func TestAC_0001_18_確定後は明細を変えられない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 1}}, 10)
	if err != nil {
		t.Fatal(err)
	}
	if err := o.ChangeLines([]Line{{1, 1}}); err == nil {
		t.Fatal("エラーになるはずが、通った")
	}
	if got := o.Lines(); len(got) != 1 || got[0] != (Line{1000, 1}) {
		t.Errorf("明細が変わった: %+v", got)
	}
	if o.Amount() != ev.Amount {
		t.Errorf("税込み額が変わった: %d", o.Amount())
	}
}

// AC-0001-19
func TestAC_0001_19_確定後は割引率を変えられない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 1}}, 10)
	if err != nil {
		t.Fatal(err)
	}
	// 割引率だけを変える操作は無く、クーポンの付け替えが割引率の変更にあたる
	if err := o.ApplyCoupon(Coupon{DiscountPercent: 50}); err == nil {
		t.Fatal("エラーになるはずが、通った")
	}
	if o.DiscountPercent() != 10 {
		t.Errorf("割引率が変わった: %v", o.DiscountPercent())
	}
	if o.Amount() != ev.Amount {
		t.Errorf("税込み額が変わった: %d", o.Amount())
	}
}

// AC-0001-20
func TestAC_0001_20_二枚目のクーポンは注文全体を受け付けない(t *testing.T) {
	o := NewOrder([]Line{{1000, 1}})
	if err := o.ApplyCoupon(Coupon{DiscountPercent: 10}); err != nil {
		t.Fatal(err)
	}
	_ = o.ApplyCoupon(Coupon{DiscountPercent: 20}) // 2 枚目：確定のときに全体を拒否する
	ev, err := o.Confirm("O-1")
	expectRejected(t, o, ev, err)
}

// AC-0001-21
func TestAC_0001_21_明細0件は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, nil, 0)
	expectRejected(t, o, ev, err)
}

// AC-0001-22
func TestAC_0001_22_数量0は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 0}}, 0)
	expectRejected(t, o, ev, err)
}

// AC-0001-23
func TestAC_0001_23_負の単価は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{-1, 1}}, 0)
	expectRejected(t, o, ev, err)
}

// AC-0001-24
func TestAC_0001_24_整数でない単価は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{100.5, 1}}, 0)
	expectRejected(t, o, ev, err)
}

// AC-0001-25
func TestAC_0001_25_整数でない数量は受け付けない(t *testing.T) {
	o, ev, err := confirm(t, []Line{{1000, 1.5}}, 0)
	expectRejected(t, o, ev, err)
}

// AC-0001-26
func TestAC_0001_26_割引率99パーセントで11円(t *testing.T) {
	ev := mustConfirm(t, []Line{{1000, 1}}, 99)
	if ev.Amount != 11 {
		t.Errorf("税込み額 = %d, want 11", ev.Amount)
	}
}

// AC-0001-27
func TestAC_0001_27_単価0は受け付けて0円(t *testing.T) {
	ev := mustConfirm(t, []Line{{0, 1}}, 0)
	if ev.Amount != 0 {
		t.Errorf("税込み額 = %d, want 0", ev.Amount)
	}
}
