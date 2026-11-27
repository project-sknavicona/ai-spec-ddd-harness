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
