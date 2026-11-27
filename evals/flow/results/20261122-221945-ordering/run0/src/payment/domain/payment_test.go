package domain

import (
	"errors"
	"testing"
)

type fakeGateway struct {
	calls []Money
	err   error
}

func (g *fakeGateway) Authorize(amount Money) error {
	g.calls = append(g.calls, amount)
	return g.err
}

// AC-0001-16
func TestAC_0001_16_RequestsSameAmount(t *testing.T) {
	g := &fakeGateway{}
	p := NewPayment(OrderConfirmed{OrderID: "O-1", Amount: 990})
	ev, err := p.Authorize(g)
	if err != nil {
		t.Fatal(err)
	}
	if len(g.calls) != 1 || g.calls[0] != 990 {
		t.Errorf("決済代行への承認額 = %v, want [990]", g.calls)
	}
	if ev.Amount != 990 || ev.Kind != KindAuthorized || p.State() != StateAuthorized {
		t.Errorf("PaymentAuthorized = %+v, state = %v", ev, p.State())
	}
}

// AC-0001-17
func TestAC_0001_17_ZeroAmountNotRequired(t *testing.T) {
	g := &fakeGateway{}
	p := NewPayment(OrderConfirmed{OrderID: "O-1", Amount: 0})
	ev, err := p.Authorize(g)
	if err != nil {
		t.Fatal(err)
	}
	if len(g.calls) != 0 {
		t.Errorf("決済代行に承認を求めた: %v", g.calls)
	}
	if p.State() != StateNotRequired {
		t.Errorf("state = %v", p.State())
	}
	if ev.Amount != 0 || ev.OrderID != "O-1" || ev.Kind != KindNotRequired {
		t.Errorf("PaymentAuthorized = %+v", ev)
	}
}

// AC-0001-25（決済代行が承認しないとき、決済は失敗になり、承認の知らせは出ない）
func TestAC_0001_25_GatewayRejects(t *testing.T) {
	g := &fakeGateway{err: errors.New("拒否")}
	p := NewPayment(OrderConfirmed{OrderID: "O-1", Amount: 990})
	ev, err := p.Authorize(g)
	if err == nil || p.State() != StateFailed || ev != (PaymentAuthorized{}) {
		t.Errorf("err = %v, state = %v, ev = %+v", err, p.State(), ev)
	}
}
