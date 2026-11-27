package e2e

import (
	"testing"

	ordering "example.com/shop/src/ordering/domain"
	payment "example.com/shop/src/payment/domain"
	settlement "example.com/shop/src/settlement/domain"
)

func run(o *ordering.Order) (order, authorized, settled int64) {
	total := o.Total()
	auth := payment.Authorize(payment.Money(total))
	s := settlement.Settle(settlement.Money(auth.Amount))
	return int64(total), int64(auth.Amount), int64(s)
}

// AC-0001-01 E2E-0001: 注文・決済・精算がすべて 990 円
func TestAC_0001_01_FlowWithCoupon(t *testing.T) {
	o := ordering.NewOrder(ordering.Line{Price: 1000})
	o.ApplyCoupon(ordering.Coupon{PercentOff: 10})
	a, b, c := run(o)
	if a != 990 || b != 990 || c != 990 {
		t.Fatalf("注文 %d・承認 %d・精算 %d, want すべて 990", a, b, c)
	}
}

// AC-0001-02 E2E-0001: クーポン無しはすべて 1,100 円
func TestAC_0001_02_FlowWithoutCoupon(t *testing.T) {
	a, b, c := run(ordering.NewOrder(ordering.Line{Price: 1000}))
	if a != 1100 || b != 1100 || c != 1100 {
		t.Fatalf("注文 %d・承認 %d・精算 %d, want すべて 1100", a, b, c)
	}
}

// E2E-0001: 端数のある 2 明細でも、精算額 = 注文の明細ごとの税込み額の合計（受入基準とは別の入力）
func TestE2E_0001_FlowRoundingPerLine(t *testing.T) {
	o := ordering.NewOrder(ordering.Line{Price: 999}, ordering.Line{Price: 5})
	o.ApplyCoupon(ordering.Coupon{PercentOff: 10})
	// 999: 割引 99 → 900 → 990。 5: 割引 0 → 5 → 5.5 → 6。合計 996
	a, b, c := run(o)
	if a != 996 || b != 996 || c != 996 {
		t.Fatalf("注文 %d・承認 %d・精算 %d, want すべて 996", a, b, c)
	}
}
