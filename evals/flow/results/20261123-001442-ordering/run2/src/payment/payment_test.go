package payment

import "testing"

// 決済は、注文が確定した税込み額の合計を受け取って承認する。
// 受け取る額は注文の確定額なので、四捨五入しても変わらない。

// 受入基準との結び付きは、注文から精算まで通して確かめる src/settlement/chain_test.go にある。
func TestAuthorizeKeepsGivenAmount(t *testing.T) {
	for _, amount := range []Money{990, 8, 0, 12, 16, 495, 1100} {
		p := New()
		if err := p.Authorize(amount); err != nil {
			t.Fatal(err)
		}
		if p.Approved() != amount {
			t.Fatalf("approved = %d, want %d", p.Approved(), amount)
		}
	}
}
