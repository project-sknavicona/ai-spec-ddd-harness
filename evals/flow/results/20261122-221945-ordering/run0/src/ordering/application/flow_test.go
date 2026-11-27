package application

import (
	"errors"
	"math/big"
	"testing"

	ordering "example.com/shop/src/ordering/domain"
	paymentapp "example.com/shop/src/payment/application"
	payment "example.com/shop/src/payment/domain"
	settlementapp "example.com/shop/src/settlement/application"
	settlement "example.com/shop/src/settlement/domain"
)

// Checkout は、確定 → 決済 → 精算を、本番のハンドラでつなぐ（流れの起点の文脈の application 層に置く結合テスト用）。
func Checkout(o *ordering.Order, g payment.Gateway) (settlement.Settlement, error) {
	confirmed, err := o.Confirm()
	if err != nil {
		return settlement.Settlement{}, err
	}
	authorized, err := paymentapp.OnOrderConfirmed(confirmed, g)
	if err != nil {
		return settlement.Settlement{}, err
	}
	return settlementapp.OnPaymentAuthorized(authorized)
}

type gateway struct {
	amounts []payment.Money
	err     error
}

func (g *gateway) Authorize(a payment.Money) error {
	g.amounts = append(g.amounts, a)
	return g.err
}

func newOrder(t *testing.T, nets []int64, fixed int64) *ordering.Order {
	t.Helper()
	o := ordering.NewOrder("O-1")
	for _, n := range nets {
		if err := o.AddLine(n); err != nil {
			t.Fatal(err)
		}
	}
	if fixed > 0 {
		if err := o.ApplyCoupon(ordering.NewFixedCoupon("C", big.NewRat(fixed, 1))); err != nil {
			t.Fatal(err)
		}
	}
	return o
}

// AC-0001-20、AC-0001-24
func TestAC_0001_20_24_EndToEnd(t *testing.T) {
	o := newOrder(t, []int64{100, 200}, 100)
	g := &gateway{}
	s, err := Checkout(o, g)
	if err != nil {
		t.Fatal(err)
	}
	if len(g.amounts) != 1 {
		t.Fatalf("決済代行への承認の回数 = %d, want 1", len(g.amounts))
	}
	if o.Total() != 220 || g.amounts[0] != 220 || s.Amount != 220 || s.Origin != settlement.OriginAuthorized {
		t.Errorf("注文 %d・承認額 %v・精算 %+v, want すべて 220", o.Total(), g.amounts, s)
	}
}

// AC-0001-15・17・19（0 円の流れ：承認を求めず、精算額も 0 円）
func TestAC_0001_15_17_19_ZeroAmountFlow(t *testing.T) {
	o := newOrder(t, []int64{500}, 800)
	g := &gateway{}
	s, err := Checkout(o, g)
	if err != nil {
		t.Fatal(err)
	}
	if o.Total() != 0 || len(g.amounts) != 0 || s.Amount != 0 || s.Origin != settlement.OriginNotRequired {
		t.Errorf("注文 %d・承認の回数 %d・精算 %+v", o.Total(), len(g.amounts), s)
	}
}

// AC-0001-25
func TestAC_0001_25_GatewayRejectsNoSettlement(t *testing.T) {
	o := newOrder(t, []int64{1000}, 0)
	g := &gateway{err: errors.New("拒否")}
	s, err := Checkout(o, g)
	if err == nil || s != (settlement.Settlement{}) {
		t.Errorf("err = %v, 精算 = %+v", err, s)
	}
}
