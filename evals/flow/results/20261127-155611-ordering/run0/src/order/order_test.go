package order

import (
	"errors"
	"testing"
)

func newOrderWith(t *testing.T, discount DiscountPercent, lines ...Line) *Order {
	t.Helper()
	o := NewOrder("A")
	for _, l := range lines {
		if err := o.AddLine(l.Price, l.Qty); err != nil {
			t.Fatalf("AddLine: %v", err)
		}
	}
	if err := o.ApplyCoupon(discount); err != nil { // 0 も実際に適用する
		t.Fatalf("ApplyCoupon: %v", err)
	}
	return o
}

func total(t *testing.T, discount DiscountPercent, lines ...Line) Money {
	t.Helper()
	ev, err := newOrderWith(t, discount, lines...).Confirm()
	if err != nil {
		t.Fatalf("Confirm: %v", err)
	}
	return ev.TotalAmount
}

func expect(t *testing.T, got, want Money) {
	t.Helper()
	if got != want {
		t.Errorf("税込み額 = %d, want %d", got, want)
	}
}

// AC-0001-01
func TestAC_0001_01_割引10パーセントで990円(t *testing.T) {
	expect(t, total(t, 10, Line{1000, 1}), 990)
}

// AC-0001-02
func TestAC_0001_02_明細ごとに四捨五入して合計する(t *testing.T) {
	expect(t, total(t, 0, Line{5, 1}, Line{5, 1}), 12)
}

// AC-0001-03
func TestAC_0001_03_割引15パーセントで2802円(t *testing.T) {
	expect(t, total(t, 15, Line{999, 3}), 2802)
}

// AC-0001-04
func TestAC_0001_04_途中で丸めず税を先にもしない(t *testing.T) {
	expect(t, total(t, 5, Line{9, 1}), 9)
}

// AC-0001-05
func TestAC_0001_05_割引50パーセントで3円(t *testing.T) {
	expect(t, total(t, 50, Line{5, 1}), 3)
}

// AC-0001-06
func TestAC_0001_06_割引なしで1100円(t *testing.T) {
	expect(t, total(t, 0, Line{1000, 1}), 1100)
}

// AC-0001-07
func TestAC_0001_07_割引100パーセントで0円(t *testing.T) {
	expect(t, total(t, 100, Line{1000, 1}), 0)
}

func mustDomainError(t *testing.T, err error) {
	t.Helper()
	if !errors.Is(err, ErrDomain) {
		t.Errorf("ドメインエラーを期待したが %v", err)
	}
}

// AC-0001-08
func TestAC_0001_08_範囲外の割引率を拒否する(t *testing.T) {
	for _, v := range []float64{-1, 101, 12.5} {
		if _, err := NewDiscountPercent(v); err == nil {
			t.Errorf("%v を受け付けた", v)
		} else {
			mustDomainError(t, err)
		}
	}
	// 12.5 は型の入口（NewDiscountPercent）で止まるので、注文には届かない。
	for _, v := range []DiscountPercent{-1, 101} {
		o := NewOrder("A")
		_ = o.AddLine(100, 1)
		n := len(o.Events())
		mustDomainError(t, o.ApplyCoupon(v))
		if len(o.Events()) != n || o.Discount() != 0 || o.State() != StateDraft {
			t.Errorf("拒否したのに状態かイベントが変わった")
		}
	}
	for _, v := range []float64{0, 100} {
		if _, err := NewDiscountPercent(v); err != nil {
			t.Errorf("%v を拒否した: %v", v, err)
		}
		o := NewOrder("A")
		_ = o.AddLine(100, 1)
		if err := o.ApplyCoupon(DiscountPercent(v)); err != nil || o.Discount() != DiscountPercent(v) {
			t.Errorf("ApplyCoupon(%v) = %v, 割引率 %d", v, err, o.Discount())
		}
		mustDomainError(t, o.ApplyCoupon(50)) // 0 でも、2 回目は拒否する
	}
}

// AC-0001-09
func TestAC_0001_09_範囲外の単価と数量を拒否する(t *testing.T) {
	for _, v := range []float64{-1, 12.5} {
		_, err := NewPrice(v)
		mustDomainError(t, err)
	}
	for _, v := range []float64{0, 1.5} {
		_, err := NewQuantity(v)
		mustDomainError(t, err)
	}
	// 12.5 と 1.5 は型の入口（NewPrice・NewQuantity）で止まるので、注文には届かない。
	o := NewOrder("A")
	mustDomainError(t, o.AddLine(-1, 1))
	mustDomainError(t, o.AddLine(100, 0))
	if len(o.Events()) != 0 || len(o.Lines()) != 0 {
		t.Errorf("拒否したのに状態かイベントが変わった")
	}
	if _, err := NewPrice(0); err != nil {
		t.Errorf("単価 0 を拒否した")
	}
	if err := o.AddLine(0, 1); err != nil {
		t.Errorf("単価 0・数量 1 を拒否した: %v", err)
	}
}

// AC-0001-10
func TestAC_0001_10_明細0行では確定できない(t *testing.T) {
	o := NewOrder("A")
	_, err := o.Confirm()
	mustDomainError(t, err)
	if o.State() != StateDraft || len(o.Events()) != 0 {
		t.Errorf("拒否したのに状態かイベントが変わった")
	}
}

// AC-0001-11
func TestAC_0001_11_クーポンは1回だけ(t *testing.T) {
	o := newOrderWith(t, 10, Line{100, 1})
	n := len(o.Events())
	mustDomainError(t, o.ApplyCoupon(20))
	if o.Discount() != 10 || len(o.Events()) != n {
		t.Errorf("割引率 = %d, イベント %d 件（%d 件のはず）", o.Discount(), len(o.Events()), n)
	}
}

// AC-0001-12
func TestAC_0001_12_確定後は変えられない(t *testing.T) {
	o := newOrderWith(t, 10, Line{100, 1})
	if _, err := o.Confirm(); err != nil {
		t.Fatal(err)
	}
	n := len(o.Events())
	mustDomainError(t, o.AddLine(1, 1))
	mustDomainError(t, o.ApplyCoupon(20))
	_, err := o.Confirm()
	mustDomainError(t, err)
	if len(o.Events()) != n || o.Discount() != 10 || len(o.Lines()) != 1 {
		t.Errorf("確定後に注文が変わった")
	}
}

// AC-0001-12（クーポン未適用のまま確定した注文にも、クーポンは適用できない）
func TestAC_0001_12_クーポン未適用で確定した注文にも適用できない(t *testing.T) {
	o := NewOrder("A")
	_ = o.AddLine(100, 1)
	if _, err := o.Confirm(); err != nil {
		t.Fatal(err)
	}
	mustDomainError(t, o.ApplyCoupon(10))
	if o.Discount() != 0 {
		t.Errorf("割引率が変わった")
	}
}

// AC-0001-02（桁あふれ）決済と精算が受け取れない大きな合計は、確定の前に拒否する
func TestAC_0001_02_大きすぎる合計は確定しない(t *testing.T) {
	o := NewOrder("A")
	_ = o.AddLine(1<<52, 3)
	_, err := o.Confirm()
	mustDomainError(t, err)
	if o.State() != StateDraft {
		t.Errorf("拒否したのに確定した")
	}
}
