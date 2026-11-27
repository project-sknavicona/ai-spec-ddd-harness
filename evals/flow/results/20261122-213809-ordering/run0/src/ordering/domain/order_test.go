package domain

import "testing"

// AC-0001-01 REQ-0001-01: 税の前に割り引く（1,000 円・10% 引き → 税込み 990 円）
func TestAC_0001_01_OrderTotalWithCoupon(t *testing.T) {
	o := NewOrder(Line{Price: 1000})
	o.ApplyCoupon(Coupon{PercentOff: 10})
	if got := o.Total(); got != 990 {
		t.Fatalf("税込み額 = %d, want 990", got)
	}
}

// AC-0001-02 REQ-0001-01: クーポン無しは割引されない（1,100 円）
func TestAC_0001_02_OrderTotalWithoutCoupon(t *testing.T) {
	o := NewOrder(Line{Price: 1000})
	if got := o.Total(); got != 1100 {
		t.Fatalf("税込み額 = %d, want 1100", got)
	}
}

// AC-0001-03 REQ-0001-02: 割引額の端数は切り捨て（999 円・10% → 99 円、税込み 990 円）
func TestAC_0001_03_DiscountFloored(t *testing.T) {
	o := NewOrder(Line{Price: 999})
	o.ApplyCoupon(Coupon{PercentOff: 10})
	if got := o.Discount(); got != 99 {
		t.Fatalf("割引額 = %d, want 99", got)
	}
	if got := o.Total(); got != 990 {
		t.Fatalf("税込み額 = %d, want 990", got)
	}
}

// AC-0001-03 REQ-0001-02: 割引額の切り捨ては明細ごと（99.9 円→99、0.5 円→0。合計で切り捨てると 100 になる）
func TestAC_0001_03_DiscountFlooredPerLine(t *testing.T) {
	o := NewOrder(Line{Price: 999}, Line{Price: 5})
	o.ApplyCoupon(Coupon{PercentOff: 10})
	if got := o.Discount(); got != 99 {
		t.Fatalf("割引額 = %d, want 99", got)
	}
}
