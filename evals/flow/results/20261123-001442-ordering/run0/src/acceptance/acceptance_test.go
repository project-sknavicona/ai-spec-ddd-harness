package acceptance

import "testing"

func check(t *testing.T, lines []Line, discount, want int) {
	t.Helper()
	order, payment, settlement := Settle(lines, discount)
	if order != want || payment != want || settlement != want {
		t.Fatalf("注文=%d 決済=%d 精算=%d, 期待=%d", order, payment, settlement, want)
	}
}

// AC-0001-01
func TestAC_0001_01_割引10パーセント(t *testing.T) {
	check(t, []Line{{1000, 1}}, 10, 990)
}

// AC-0001-02
func TestAC_0001_02_クーポン無し(t *testing.T) {
	check(t, []Line{{1000, 1}}, 0, 1100)
}

// AC-0001-03
func TestAC_0001_03_割引100パーセント(t *testing.T) {
	check(t, []Line{{1000, 1}}, 100, 0)
}

// AC-0001-04
func TestAC_0001_04_明細ごとに四捨五入(t *testing.T) {
	check(t, []Line{{5, 1}, {5, 1}}, 0, 12)
}

// AC-0001-05
func TestAC_0001_05_割引後を丸めない(t *testing.T) {
	check(t, []Line{{999, 1}}, 15, 934)
}

// AC-0001-06
func TestAC_0001_06_複数明細と割引(t *testing.T) {
	check(t, []Line{{100, 3}, {250, 2}}, 20, 704)
}

// AC-0001-07
func TestAC_0001_07_途中で丸めると誤り(t *testing.T) {
	check(t, []Line{{995, 1}}, 15, 930)
}

// AC-0001-08
func TestAC_0001_08_五分は切り上げ(t *testing.T) {
	check(t, []Line{{15, 1}}, 0, 17)
}

// AC-0001-09
func TestAC_0001_09_注文から通すと精算額は12円(t *testing.T) {
	// 税抜き 5 円の明細 2 件。丸める前の合計 11.0 円から計算し直した 11 円ではない。
	check(t, []Line{{5, 1}, {5, 1}}, 0, 12)
}
