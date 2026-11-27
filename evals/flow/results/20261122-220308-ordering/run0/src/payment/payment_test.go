package payment

import "testing"

type fakeGateway struct {
	calls   int
	amounts []Money
}

func (g *fakeGateway) Authorize(orderID string, amount Money) error {
	g.calls++
	g.amounts = append(g.amounts, amount)
	return nil
}

// AC-0001-10
func TestAC_0001_10_0円の決済は決済代行を呼ばずに完了する(t *testing.T) {
	gw := &fakeGateway{}
	ev, err := Request("O1", 0, gw)
	if err != nil {
		t.Fatal(err)
	}
	if gw.calls != 0 {
		t.Fatalf("gateway called %d times", gw.calls)
	}
	if ev.OrderID != "O1" || ev.Amount != 0 {
		t.Fatalf("event=%+v", ev)
	}
}

// AC-0001-01（注文の金額は、承認額とイベントの額のどちらにも、そのまま渡る）
func TestAC_0001_01_承認額は注文の金額のまま(t *testing.T) {
	gw := &fakeGateway{}
	ev, err := Request("O1", 990, gw)
	if err != nil {
		t.Fatal(err)
	}
	if len(gw.amounts) != 1 || gw.amounts[0] != 990 || ev.Amount != 990 {
		t.Fatalf("authorized=%v event=%+v", gw.amounts, ev)
	}
}

// AC-0001-19
func TestAC_0001_19_負の請求額は拒否する(t *testing.T) {
	gw := &fakeGateway{}
	if _, err := Request("O1", -1, gw); err != ErrNegativeAmount || gw.calls != 0 {
		t.Fatalf("err=%v calls=%d", err, gw.calls)
	}
}
