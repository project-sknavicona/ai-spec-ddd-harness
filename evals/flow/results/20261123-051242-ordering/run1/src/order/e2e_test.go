package order_test

import (
	"testing"

	"example.com/shop/src/order"
	"example.com/shop/src/payment"
	"example.com/shop/src/settlement"
)

// through は、注文の確定から決済の承認、精算まで通し、3 つの額を返す。
func through(t *testing.T, lines []order.Line, percent order.DiscountRate) (o, p, s int) {
	t.Helper()
	ord := order.NewOrder(lines)
	if percent != 0 {
		if err := ord.ApplyCoupon(order.Coupon{DiscountPercent: percent}); err != nil {
			t.Fatal(err)
		}
	}
	confirmed, err := ord.Confirm("O-1")
	if err != nil {
		t.Fatalf("確定できるはずが、エラー: %v", err)
	}
	authorized := payment.Authorize(confirmed.OrderID, payment.Money(confirmed.Amount))
	settled := settlement.Settle(authorized.OrderID, settlement.Money(authorized.Amount))
	return int(confirmed.Amount), int(authorized.Amount), int(settled.Amount)
}

func expectAll(t *testing.T, o, p, s, want int) {
	t.Helper()
	if o != want || p != want || s != want {
		t.Errorf("注文=%d 承認=%d 精算=%d, すべて %d のはず", o, p, s, want)
	}
}

// AC-0001-13
func TestAC_0001_13_注文から精算まで通して995円(t *testing.T) {
	o, p, s := through(t, []order.Line{{Price: 1000, Qty: 1}, {Price: 5, Qty: 1}}, 10)
	expectAll(t, o, p, s, 995)
}

// 通しの約束 E2E-0001・E2E-0002：明細ごとの丸め（12 円）を、決済・精算が丸め直さない。
func TestE2E_明細ごとの丸めを通して12円(t *testing.T) {
	o, p, s := through(t, []order.Line{{Price: 5, Qty: 1}, {Price: 5, Qty: 1}}, 0)
	expectAll(t, o, p, s, 12)
}

// 通しの約束 E2E-0001・E2E-0002：割引率 100% の 0 円の注文も、0 円のまま通す。
func TestE2E_割引100パーセントは0円のまま通る(t *testing.T) {
	o, p, s := through(t, []order.Line{{Price: 1000, Qty: 1}}, 100)
	expectAll(t, o, p, s, 0)
}
