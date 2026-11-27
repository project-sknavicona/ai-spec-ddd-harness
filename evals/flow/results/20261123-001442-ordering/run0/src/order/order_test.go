package order

import "testing"

// AC-0001-04
func TestAC_0001_04_注文は明細ごとに四捨五入して合計(t *testing.T) {
	if got := Total([]Line{{5, 1}, {5, 1}}, 0); got != 12 {
		t.Fatalf("got %d, want 12", got)
	}
}

// AC-0001-07
func TestAC_0001_07_割引後の税抜き額を丸めない(t *testing.T) {
	if got := Total([]Line{{995, 1}}, 15); got != 930 {
		t.Fatalf("got %d, want 930", got)
	}
}

// AC-0001-08
func TestAC_0001_08_五分は切り上げ(t *testing.T) {
	if got := Total([]Line{{15, 1}}, 0); got != 17 {
		t.Fatalf("got %d, want 17", got)
	}
}

// AC-0001-06
func TestAC_0001_06_明細ごとの税込み額(t *testing.T) {
	if got := LineAmount(Line{100, 3}, 20); got != 264 {
		t.Fatalf("明細1 got %d, want 264", got)
	}
	if got := LineAmount(Line{250, 2}, 20); got != 440 {
		t.Fatalf("明細2 got %d, want 440", got)
	}
}
