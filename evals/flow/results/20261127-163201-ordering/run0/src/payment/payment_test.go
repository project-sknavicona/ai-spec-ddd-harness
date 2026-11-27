package payment

import "testing"

// AC-0001-06（承認の入力は、注文の請求額 12 円。注文側は AC-0001-03 が確かめる）
func TestAC_0001_06_承認額は請求額と同じ(t *testing.T) {
	if got := Authorize(12); got != 12 {
		t.Fatalf("承認額 = %d, want 12", got)
	}
}

// AC-0001-08（決済の側。請求額 0 円は AC-0001-08 の割引率 100% から出る）
func TestAC_0001_08_0円でも承認する(t *testing.T) {
	if got := Authorize(0); got != 0 {
		t.Fatalf("承認額 = %d, want 0", got)
	}
}
