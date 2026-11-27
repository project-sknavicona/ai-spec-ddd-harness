package payment

import (
	"errors"
	"testing"
)

type fakeGateway struct{ calls []Money }

func (g *fakeGateway) Authorize(orderID string, amount Money) error {
	g.calls = append(g.calls, amount)
	return nil
}

// AC-0001-13
func TestAC_0001_13_合計をそのまま承認額として保持する(t *testing.T) {
	s := NewService(&fakeGateway{})
	ev, created, err := s.Receive("A", 12)
	if err != nil || !created {
		t.Fatalf("created=%v err=%v", created, err)
	}
	if ev.AuthorizedAmount != 12 || ev.OrderID != "A" {
		t.Errorf("ev = %+v", ev)
	}
	if p, ok := s.Get("A"); !ok || p.Amount != 12 {
		t.Errorf("保持した決済 = %+v", p)
	}
}

// AC-0001-14
func TestAC_0001_14_同じ注文の決済は1件だけ(t *testing.T) {
	gw := &fakeGateway{}
	s := NewService(gw)
	_, _, _ = s.Receive("A", 12)
	ev, created, err := s.Receive("A", 99)
	if err != nil || created || ev != (PaymentAuthorized{}) {
		t.Errorf("ev=%+v created=%v err=%v", ev, created, err)
	}
	if len(gw.calls) != 1 {
		t.Errorf("決済代行を %d 回呼んだ（1 回のはず）", len(gw.calls))
	}
	// 重複の確認は検証より先：円未満の合計でも、既存の決済を変えない
	if _, created, err := s.Receive("A", 11.5); err != nil || created {
		t.Errorf("created=%v err=%v", created, err)
	}
	if s.Count() != 1 {
		t.Errorf("決済の件数 = %d", s.Count())
	}
	if p, _ := s.Get("A"); p.Amount != 12 {
		t.Errorf("承認額 = %d, want 12", p.Amount)
	}
}

// AC-0001-15
func TestAC_0001_15_円未満の合計は拒否する(t *testing.T) {
	s := NewService(&fakeGateway{})
	_, _, err := s.Receive("A", 11.5)
	if !errors.Is(err, ErrDomain) {
		t.Errorf("err = %v", err)
	}
	if s.Count() != 0 {
		t.Errorf("決済が作られた")
	}
}

// AC-0001-16
func TestAC_0001_16_0円は決済代行を呼ばずに承認済みにする(t *testing.T) {
	gw := &fakeGateway{}
	s := NewService(gw)
	ev, created, err := s.Receive("A", 0)
	if err != nil || !created || ev.AuthorizedAmount != 0 {
		t.Fatalf("ev=%+v created=%v err=%v", ev, created, err)
	}
	if len(gw.calls) != 0 {
		t.Errorf("決済代行を呼んだ")
	}
	if p, _ := s.Get("A"); p.State != StateAuthorized {
		t.Errorf("state = %v", p.State)
	}
}

// AC-0001-17
func TestAC_0001_17_0円でなければ決済代行に依頼する(t *testing.T) {
	gw := &fakeGateway{}
	s := NewService(gw)
	if _, _, err := s.Receive("A", 1); err != nil {
		t.Fatal(err)
	}
	if len(gw.calls) != 1 || gw.calls[0] != 1 {
		t.Errorf("calls = %v", gw.calls)
	}
}
