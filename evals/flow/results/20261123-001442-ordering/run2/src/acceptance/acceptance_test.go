package acceptance

import "testing"

func TestSettleChain(t *testing.T) {
	cases := []struct {
		name    string
		lines   []Line
		percent int
		want    int
	}{
		{"1000円10%", []Line{{1000, 1}}, 10, 990},
		{"15円50%", []Line{{15, 1}}, 50, 8},
		{"100%", []Line{{1000, 1}}, 100, 0},
		{"5円2本", []Line{{5, 1}, {5, 1}}, 0, 12},
		{"15円2本50%", []Line{{15, 1}, {15, 1}}, 50, 16},
		{"複数明細10%", []Line{{100, 3}, {200, 1}}, 10, 495},
		{"範囲外は割引なし", []Line{{1000, 1}}, 101, 1100},
	}
	for _, c := range cases {
		o, p, s := Settle(c.lines, c.percent)
		if o != c.want || p != c.want || s != c.want {
			t.Errorf("%s: got (%d,%d,%d), want %d", c.name, o, p, s, c.want)
		}
	}
}
