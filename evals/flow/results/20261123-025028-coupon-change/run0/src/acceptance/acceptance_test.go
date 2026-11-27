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
		{"割引率10%", []Line{{1000, 1}}, Coupon{Percent: 10}, 990},
		{"定額300円", []Line{{1000, 1}}, Coupon{Amount: 300}, 770},
		{"定額を按分", []Line{{1000, 1}, {500, 1}}, Coupon{Amount: 300}, 1320},
		{"余りは最大の明細", []Line{{100, 1}, {200, 1}}, Coupon{Amount: 100}, 220},
		{"余りは最大の明細（合計に出る例）", []Line{{1, 1}, {5, 1}}, Coupon{Amount: 1}, 5},
		{"同額の明細で余りが出る", []Line{{100, 1}, {100, 1}, {100, 1}}, Coupon{Amount: 100}, 221},
		{"0円の明細", []Line{{0, 1}}, Coupon{Amount: 300}, 0},
		{"合計超えは0円", []Line{{500, 1}}, Coupon{Amount: 800}, 0},
	}
	for _, c := range cases {
		o, p, s := SettleCoupon(c.lines, c.c)
		if o != c.want || p != c.want || s != c.want {
			t.Errorf("%s: %d,%d,%d want %d", c.name, o, p, s, c.want)
		}
	}
}
