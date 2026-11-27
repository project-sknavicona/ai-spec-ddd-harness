package acceptance

import "testing"

func check(t *testing.T, lines []Line, discount int, want int) {
	t.Helper()
	o, p, s := Settle(lines, discount)
	if o != want || p != want || s != want {
		t.Errorf("注文=%d 承認額=%d 精算額=%d, すべて %d のはず", o, p, s, want)
	}
}

// AC-0001-21
func TestAC_0001_21_割引10パーセントで三者が990円(t *testing.T) {
	check(t, []Line{{1000, 1}}, 10, 990)
}

// AC-0001-22
func TestAC_0001_22_明細ごとの丸めで三者が12円(t *testing.T) {
	check(t, []Line{{5, 1}, {5, 1}}, 0, 12)
}

// AC-0001-23
func TestAC_0001_23_割引0と100で三者が一致する(t *testing.T) {
	check(t, []Line{{1000, 1}}, 0, 1100)
	check(t, []Line{{1000, 1}}, 100, 0)
}
