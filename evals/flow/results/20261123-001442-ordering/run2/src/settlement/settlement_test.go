package settlement

import "testing"

// 精算は、決済の承認額を受け取って精算する。
// 受け取る額は整数なので、1 円未満の切り捨てでも変わらない。

// 受入基準との結び付きは、注文から精算まで通して確かめる chain_test.go にある。
func TestSettleKeepsGivenAmount(t *testing.T) {
	for _, amount := range []Money{990, 8, 0, 12, 16, 495, 1100} {
		s := New()
		if err := s.Settle(amount); err != nil {
			t.Fatal(err)
		}
		if s.Amount() != amount {
			t.Fatalf("settled = %d, want %d", s.Amount(), amount)
		}
	}
}
