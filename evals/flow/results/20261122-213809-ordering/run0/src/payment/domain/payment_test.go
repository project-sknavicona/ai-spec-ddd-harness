package domain

import "testing"

// E2E-0001（流れ全体の受入は src/e2e が確かめる）: 決済は注文の合計をそのまま承認額にする（計算し直さない）
func TestE2E_0001_AuthorizeKeepsOrderTotal(t *testing.T) {
	if got := Authorize(990).Amount; got != 990 {
		t.Fatalf("承認額 = %d, want 990", got)
	}
}
