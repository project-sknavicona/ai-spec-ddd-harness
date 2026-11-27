package order

import "testing"

// AC-0001-01
func TestAC_0001_01_割引率10パーセントで990円(t *testing.T) {
	got := Total([]Line{{Price: 1000, Qty: 1}}, 10)
	if got != 990 {
		t.Fatalf("請求額 = %d, want 990", got)
	}
}

// AC-0001-02
func TestAC_0001_02_ちょうど280_5円は281円に切り上げる(t *testing.T) {
	got := Total([]Line{{Price: 100, Qty: 3}}, 15)
	if got != 281 {
		t.Fatalf("請求額 = %d, want 281", got)
	}
}

// AC-0001-03
func TestAC_0001_03_明細ごとに丸めてから合計する(t *testing.T) {
	got := Total([]Line{{Price: 5, Qty: 1}, {Price: 5, Qty: 1}}, 0)
	if got != 12 {
		t.Fatalf("請求額 = %d, want 12", got)
	}
}

// AC-0001-04
func TestAC_0001_04_0_5未満は切り捨てる(t *testing.T) {
	got := Total([]Line{{Price: 1, Qty: 1}}, 60)
	if got != 0 {
		t.Fatalf("請求額 = %d, want 0", got)
	}
}

// AC-0001-05
func TestAC_0001_05_複数明細と数量2以上(t *testing.T) {
	got := Total([]Line{{Price: 30, Qty: 2}, {Price: 7, Qty: 3}}, 20)
	if got != 71 {
		t.Fatalf("請求額 = %d, want 71", got)
	}
}
