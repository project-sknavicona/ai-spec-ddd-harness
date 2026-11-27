package acceptance

import "testing"

// 注文・決済・精算を通して、3 つの額が一致することを確かめる（E2E-0001・E2E-0002）。
// 入力は AC-0001-01〜05 と同じ。5 円 2 行の例は AC-0001-06・AC-0001-07 の Given を作る。
func TestSettleThrough(t *testing.T) {
	cases := []struct {
		name     string
		lines    []Line
		discount int
		want     int
	}{
		{"割引あり", []Line{{1000, 1}}, 10, 990},
		{"1 円未満の端数（5 円）", []Line{{5, 1}}, 0, 6},
		{"数量 3", []Line{{333, 3}}, 0, 1099},
		{"割引率 99%", []Line{{1000, 1}}, 99, 11},
		{"端数 5 円 2 行", []Line{{5, 1}, {5, 1}}, 0, 12},
		{"割引と明細ごとの丸め", []Line{{50, 1}, {50, 1}}, 10, 100},
	}
	for _, c := range cases {
		o, p, s := Settle(c.lines, c.discount)
		if o != c.want || p != c.want || s != c.want {
			t.Errorf("%s: order=%d payment=%d settlement=%d, want %d", c.name, o, p, s, c.want)
		}
	}
}
