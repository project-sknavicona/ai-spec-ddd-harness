package ordering

import (
	"sync"
	"testing"
	"time"
)

func at(y int, m time.Month, d, h int) time.Time {
	return time.Date(y, m, d, h, 0, 0, 0, jst)
}

func newOrder(t *testing.T, id string, prices ...int64) *Order {
	t.Helper()
	lines := make([]Line, len(prices))
	for i, p := range prices {
		lines[i] = Line{UnitPrice: p, Quantity: 1}
	}
	o, err := NewOrder(id, lines)
	if err != nil {
		t.Fatal(err)
	}
	return o
}

func newCoupon(t *testing.T, rate int, expires time.Time, limit int) *Coupon {
	t.Helper()
	c, err := NewCoupon("C1", rate, expires, limit)
	if err != nil {
		t.Fatal(err)
	}
	return c
}

func mustApply(t *testing.T, o *Order, c *Coupon) {
	t.Helper()
	if err := o.ApplyCoupon(c, today); err != nil {
		t.Fatal(err)
	}
}

var today = at(2026, 11, 22, 12)
var expiresToday = at(2026, 11, 22, 0)

// AC-0001-01
func TestAC_0001_01_割引後に税を掛けて990円(t *testing.T) {
	o := newOrder(t, "O1", 1000)
	if err := o.ApplyCoupon(newCoupon(t, 10, expiresToday, 10), today); err != nil {
		t.Fatal(err)
	}
	ev, err := o.Confirm(today)
	if err != nil {
		t.Fatal(err)
	}
	if o.Amount() != 990 || ev.Amount != 990 {
		t.Fatalf("amount=%d event=%d, want 990", o.Amount(), ev.Amount)
	}
}

// AC-0001-02
func TestAC_0001_02_端数は四捨五入で50円(t *testing.T) {
	o := newOrder(t, "O1", 50)
	mustApply(t, o, newCoupon(t, 10, expiresToday, 10))
	ev, err := o.Confirm(today)
	if err != nil {
		t.Fatal(err)
	}
	if o.Amount() != 50 || ev.Amount != 50 {
		t.Fatalf("got %d / %d, want 50", o.Amount(), ev.Amount)
	}
}

// AC-0001-03
func TestAC_0001_03_明細ごとに丸めて100円(t *testing.T) {
	o := newOrder(t, "O1", 50, 50)
	mustApply(t, o, newCoupon(t, 10, expiresToday, 10))
	ev, err := o.Confirm(today)
	if err != nil {
		t.Fatal(err)
	}
	if o.Amount() != 100 || ev.Amount != 100 {
		t.Fatalf("got %d / %d, want 100", o.Amount(), ev.Amount)
	}
}

// AC-0001-04
func TestAC_0001_04_999円は989円(t *testing.T) {
	o := newOrder(t, "O1", 999)
	mustApply(t, o, newCoupon(t, 10, expiresToday, 10))
	ev, err := o.Confirm(today)
	if err != nil {
		t.Fatal(err)
	}
	if o.Amount() != 989 || ev.Amount != 989 {
		t.Fatalf("got %d / %d, want 989", o.Amount(), ev.Amount)
	}
}

// AC-0001-05
func TestAC_0001_05_期限日の翌日は適用を拒否(t *testing.T) {
	o := newOrder(t, "O1", 1000)
	err := o.ApplyCoupon(newCoupon(t, 10, expiresToday, 10), at(2026, 11, 23, 0))
	if err != ErrCouponExpired {
		t.Fatalf("err=%v", err)
	}
	if o.Amount() != 1100 {
		t.Fatalf("amount changed: %d", o.Amount())
	}
}

// AC-0001-06
func TestAC_0001_06_期限日の当日は適用して確定できる(t *testing.T) {
	o := newOrder(t, "O1", 1000)
	late := time.Date(2026, 11, 22, 23, 59, 59, 0, jst)
	if err := o.ApplyCoupon(newCoupon(t, 10, expiresToday, 10), late); err != nil {
		t.Fatal(err)
	}
	if _, err := o.Confirm(late); err != nil {
		t.Fatal(err)
	}
}

// AC-0001-07
func TestAC_0001_07_上限到達は適用を拒否(t *testing.T) {
	c := newCoupon(t, 10, expiresToday, 1)
	first := newOrder(t, "O0", 1000)
	_ = first.ApplyCoupon(c, today)
	if _, err := first.Confirm(today); err != nil {
		t.Fatal(err)
	}
	o := newOrder(t, "O1", 1000)
	if err := o.ApplyCoupon(c, today); err != ErrCouponExhausted {
		t.Fatalf("err=%v", err)
	}
	if o.Amount() != 1100 {
		t.Fatalf("amount changed: %d", o.Amount())
	}
}

// AC-0001-08
func TestAC_0001_08_下書きでは利用回数を消費しない(t *testing.T) {
	c := newCoupon(t, 10, expiresToday, 5)
	o := newOrder(t, "O1", 1000)
	_ = o.ApplyCoupon(c, today)
	if c.Used() != 0 {
		t.Fatalf("used=%d", c.Used())
	}
}

// AC-0001-09
func TestAC_0001_09_残り1回を2件が確定すると後の注文は失敗(t *testing.T) {
	c := newCoupon(t, 10, expiresToday, 1)
	a, b := newOrder(t, "A", 1000), newOrder(t, "B", 1000)
	_ = a.ApplyCoupon(c, today)
	_ = b.ApplyCoupon(c, today)
	if _, err := a.Confirm(today); err != nil {
		t.Fatal(err)
	}
	if ev, err := b.Confirm(today); err != ErrCouponExhausted || ev != (OrderConfirmed{}) {
		t.Fatalf("err=%v event=%+v", err, ev)
	}
	if b.State() != Draft || c.Used() != 1 {
		t.Fatalf("state=%v used=%d", b.State(), c.Used())
	}
}

func TestAC_0001_09_同時に確定しても上限を超えない(t *testing.T) {
	c := newCoupon(t, 10, expiresToday, 1)
	const n = 20
	orders := make([]*Order, n)
	for i := range orders {
		orders[i] = newOrder(t, "O", 1000)
		_ = orders[i].ApplyCoupon(c, today)
	}
	var wg sync.WaitGroup
	var mu sync.Mutex
	ok := 0
	for _, o := range orders {
		wg.Add(1)
		go func(o *Order) {
			defer wg.Done()
			if _, err := o.Confirm(today); err == nil {
				mu.Lock()
				ok++
				mu.Unlock()
			}
		}(o)
	}
	wg.Wait()
	if ok != 1 || c.Used() != 1 {
		t.Fatalf("confirmed=%d used=%d", ok, c.Used())
	}
}

// AC-0001-13
func TestAC_0001_13_確定時に期限切れなら確定は失敗(t *testing.T) {
	c := newCoupon(t, 10, expiresToday, 5)
	o := newOrder(t, "O1", 1000)
	_ = o.ApplyCoupon(c, today)
	if ev, err := o.Confirm(at(2026, 11, 23, 0)); err != ErrCouponExpired || ev != (OrderConfirmed{}) {
		t.Fatalf("err=%v event=%+v", err, ev)
	}
	if o.State() != Draft || c.Used() != 0 {
		t.Fatalf("state=%v used=%d", o.State(), c.Used())
	}
}

// AC-0001-14
func TestAC_0001_14_確定済みの注文には適用できない(t *testing.T) {
	o := newOrder(t, "O1", 1000)
	if _, err := o.Confirm(today); err != nil {
		t.Fatal(err)
	}
	err := o.ApplyCoupon(newCoupon(t, 10, expiresToday, 5), today)
	if err != ErrNotDraft {
		t.Fatalf("err=%v", err)
	}
	if o.Amount() != 1100 {
		t.Fatalf("amount changed: %d", o.Amount())
	}
}

// AC-0001-15
func TestAC_0001_15_2枚目のクーポンは拒否(t *testing.T) {
	o := newOrder(t, "O1", 1000)
	_ = o.ApplyCoupon(newCoupon(t, 10, expiresToday, 5), today)
	err := o.ApplyCoupon(newCoupon(t, 50, expiresToday, 5), today)
	if err != ErrCouponAlreadyApplied {
		t.Fatalf("err=%v", err)
	}
	if o.Amount() != 990 {
		t.Fatalf("amount=%d, want 990", o.Amount())
	}
}

// AC-0001-02（.5 の端数が複数あり、数量が 2 以上でも、整数で厳密に丸める）
func TestAC_0001_02_数量2以上と複数の端数でも厳密(t *testing.T) {
	// 150 円 → 148.5 → 149、50 円 × 3 = 150 円 → 148.5 → 149。合計 298
	o, err := NewOrder("O1", []Line{{UnitPrice: 150, Quantity: 1}, {UnitPrice: 50, Quantity: 3}})
	if err != nil {
		t.Fatal(err)
	}
	mustApply(t, o, newCoupon(t, 10, expiresToday, 10))
	if o.Amount() != 298 {
		t.Fatalf("got %d, want 298", o.Amount())
	}
}

// AC-0001-10 の Given（100% 割引で 0 円）と、割引率の境界
func TestAC_0001_10_100割引は0円で確定する(t *testing.T) {
	o := newOrder(t, "O1", 1000)
	mustApply(t, o, newCoupon(t, 100, expiresToday, 10))
	ev, err := o.Confirm(today)
	if err != nil {
		t.Fatal(err)
	}
	if ev.Amount != 0 || o.Amount() != 0 {
		t.Fatalf("amount=%d event=%d, want 0", o.Amount(), ev.Amount)
	}
}

func TestAC_0001_01_割引率の範囲(t *testing.T) {
	for _, r := range []int{0, 101, -1} {
		if _, err := NewCoupon("C", r, expiresToday, 1); err != ErrInvalidRate {
			t.Fatalf("rate %d: err=%v", r, err)
		}
	}
	o := newOrder(t, "O1", 1000)
	mustApply(t, o, newCoupon(t, 1, expiresToday, 1))
	if o.Amount() != 1089 { // 990 円 × 1.1
		t.Fatalf("got %d, want 1089", o.Amount())
	}
}

// AC-0001-09: 同じ注文を同時に確定しても、利用回数は 1 回だけ消費する
func TestAC_0001_09_同じ注文の二重確定は1回だけ消費する(t *testing.T) {
	c := newCoupon(t, 10, expiresToday, 5)
	o := newOrder(t, "O1", 1000)
	mustApply(t, o, c)
	var wg sync.WaitGroup
	for i := 0; i < 10; i++ {
		wg.Add(1)
		go func() { defer wg.Done(); _, _ = o.Confirm(today) }()
	}
	wg.Wait()
	if c.Used() != 1 {
		t.Fatalf("used=%d, want 1", c.Used())
	}
}

// AC-0001-16
func TestAC_0001_16_明細がない注文は確定できない(t *testing.T) {
	o, err := NewOrder("O1", nil)
	if err != nil {
		t.Fatal(err)
	}
	if ev, err := o.Confirm(today); err != ErrEmptyOrder || ev != (OrderConfirmed{}) || o.State() != Draft {
		t.Fatalf("err=%v event=%+v state=%v", err, ev, o.State())
	}
}

// AC-0001-17
func TestAC_0001_17_不正な明細の注文は作れない(t *testing.T) {
	for _, l := range []Line{{UnitPrice: 100, Quantity: 0}, {UnitPrice: -1, Quantity: 1}} {
		if o, err := NewOrder("O1", []Line{l}); err != ErrInvalidLine || o != nil {
			t.Fatalf("line=%+v err=%v", l, err)
		}
	}
}

// AC-0001-18
func TestAC_0001_18_利用回数の上限が1未満のクーポンは作れない(t *testing.T) {
	if c, err := NewCoupon("C", 10, expiresToday, 0); err != ErrInvalidLimit || c != nil {
		t.Fatalf("err=%v", err)
	}
}
