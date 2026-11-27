package domain

import "testing"

// E2E-0001（流れ全体の受入は src/e2e が確かめる）: 精算額は決済の承認額と同じ（整数の円への切り捨ては値を変えない）
func TestE2E_0001_SettleKeepsAuthorizedAmount(t *testing.T) {
	if got := Settle(990); got != 990 {
		t.Fatalf("精算額 = %d, want 990", got)
	}
}
