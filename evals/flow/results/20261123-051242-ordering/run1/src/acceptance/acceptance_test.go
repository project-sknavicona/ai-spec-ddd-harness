package acceptance

import "testing"

// 通しの確認の入口。拒否のときも 0 を返すので、0 円の確認はここでは行わない（受入基準 AC-0001-13 の確認は src/order/e2e_test.go）
func TestSettle_通して995円(t *testing.T) {
	o, p, s := Settle([]Line{{1000, 1}, {5, 1}}, 10)
	if o != 995 || p != 995 || s != 995 {
		t.Errorf("注文=%d 承認=%d 精算=%d, すべて 995 のはず", o, p, s)
	}
}

func TestSettle_例(t *testing.T) {
	cases := []struct {
		name  string
		lines []Line
		pct   int
		want  int
	}{
		{"1000円 10%割引", []Line{{1000, 1}}, 10, 990},
		{"12円（明細ごとに丸める）", []Line{{5, 1}, {5, 1}}, 0, 12},
	}
	for _, c := range cases {
		o, p, s := Settle(c.lines, c.pct)
		if o != c.want || p != c.want || s != c.want {
			t.Errorf("%s: 注文=%d 承認=%d 精算=%d, want %d", c.name, o, p, s, c.want)
		}
	}
}
