package settlement

import (
	"testing"
	"time"

	"example.com/shop/src/ordering"
	"example.com/shop/src/payment"
)

type fakeGateway struct{ amounts []payment.Money }

func (g *fakeGateway) Authorize(_ string, a payment.Money) error {
	g.amounts = append(g.amounts, a)
	return nil
}

var jst = time.FixedZone("JST", 9*60*60)

// 注文から精算まで通す。割引率と明細を与えて、各段の額を返す。
func through(t *testing.T, rate int, prices ...int64) (confirmed ordering.Money, authorized []payment.Money, completed payment.Money, settled Money, calls int) {
	t.Helper()
	now := time.Date(2026, 11, 22, 12, 0, 0, 0, jst)
	lines := make([]ordering.Line, len(prices))
	for i, p := range prices {
		lines[i] = ordering.Line{UnitPrice: p, Quantity: 1}
	}
	o, err := ordering.NewOrder("O1", lines)
	if err != nil {
		t.Fatal(err)
	}
	c, err := ordering.NewCoupon("C1", rate, now, 5)
	if err != nil {
		t.Fatal(err)
	}
	if err := o.ApplyCoupon(c, now); err != nil {
		t.Fatal(err)
	}
	ev, err := o.Confirm(now)
	if err != nil {
		t.Fatal(err)
	}
	gw := &fakeGateway{}
	done, err := payment.Request(ev.OrderID, payment.Money(ev.Amount), gw)
	if err != nil {
		t.Fatal(err)
	}
	return ev.Amount, gw.amounts, done.Amount, Record(done).Amount, len(gw.amounts)
}

// AC-0001-01（決済の承認額も 990 円）
func TestAC_0001_01_990円が承認額まで通る(t *testing.T) {
	confirmed, authorized, completed, settled, _ := through(t, 10, 1000)
	if confirmed != 990 || len(authorized) != 1 || authorized[0] != 990 || completed != 990 || settled != 990 {
		t.Fatalf("confirmed=%d authorized=%v completed=%d settled=%d", confirmed, authorized, completed, settled)
	}
}

// AC-0001-10・AC-0001-11（100% 割引の注文から精算まで）
func TestAC_0001_10_100割引は決済代行を呼ばず精算は0円(t *testing.T) {
	confirmed, _, completed, settled, calls := through(t, 100, 1000)
	if confirmed != 0 || calls != 0 || completed != 0 || settled != 0 {
		t.Fatalf("confirmed=%d calls=%d completed=%d settled=%d", confirmed, calls, completed, settled)
	}
}

// AC-0001-11
func TestAC_0001_11_0円の完了は0円で計上する(t *testing.T) {
	s := Record(payment.PaymentCompleted{OrderID: "O1", Amount: 0})
	if s.Amount != 0 || s.OrderID != "O1" {
		t.Fatalf("settlement=%+v", s)
	}
}

// AC-0001-12
func TestAC_0001_12_請求額も精算額も注文の金額と同じ(t *testing.T) {
	confirmed, authorized, completed, settled, _ := through(t, 10, 50, 50)
	if confirmed != 100 || authorized[0] != 100 || completed != 100 || settled != 100 {
		t.Fatalf("order=%d authorized=%v payment=%d settlement=%d, want 100", confirmed, authorized, completed, settled)
	}
}
