package settlement

import "testing"

// AC-0001-07（精算の入力は、承認額 71 円。注文側は AC-0001-05 が確かめる）
func TestAC_0001_07_精算額は承認額と同じ(t *testing.T) {
	if got := Settle(71); got != 71 {
		t.Fatalf("精算額 = %d, want 71", got)
	}
}

// AC-0001-08（精算の側）
func TestAC_0001_08_0円でも精算する(t *testing.T) {
	if got := Settle(0); got != 0 {
		t.Fatalf("精算額 = %d, want 0", got)
	}
}
