package acceptance

import "testing"

func TestSettle(t *testing.T) {
	cases := []struct {
		name  string
		lines []Line
		pct   int
		want  int
	}{
		{"10%割引", []Line{{1000, 1}}, 10, 990},
		{"明細ごとに丸める", []Line{{5, 1}, {5, 1}}, 0, 12},
		{"100%割引", []Line{{1000, 1}}, 100, 0},
	}
	for _, c := range cases {
		o, p, s := Settle(c.lines, c.pct)
		if o != c.want || p != c.want || s != c.want {
			t.Errorf("%s: %d,%d,%d want %d", c.name, o, p, s, c.want)
		}
	}
}

func TestSettleCoupon(t *testing.T) {
	cases := []struct {
		name  string
		lines []Line
		c     Coupon
		want  int
	}{
		{"クーポン無し", []Line{{5, 1}, {5, 1}}, Coupon{}, 12},
		{"10%割引", []Line{{1000, 1}}, Coupon{Percent: 10}, 990},
		{"300円引き", []Line{{1000, 1}}, Coupon{Amount: 300}, 770},
		{"按分", []Line{{600, 1}, {400, 1}}, Coupon{Amount: 300}, 770},
		{"余りは先の明細", []Line{{100, 1}, {100, 1}, {100, 1}}, Coupon{Amount: 100}, 221},
		{"余りは最高額の明細", []Line{{100, 1}, {300, 1}}, Coupon{Amount: 10}, 429},
		{"合計を超える", []Line{{200, 1}}, Coupon{Amount: 300}, 0},
	}
	for _, c := range cases {
		o, p, s := SettleCoupon(c.lines, c.c)
		if o != c.want || p != c.want || s != c.want {
			t.Errorf("%s: %d,%d,%d want %d", c.name, o, p, s, c.want)
		}
	}
}
