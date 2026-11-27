// Package domain は決済（payment）の集約を持つ。
package domain

import "errors"

// Money は円の金額。決済は注文の合計（整数）をそのまま受け取る。
type Money int64

type State string

const (
	StateRequested   State = "requested"
	StateAuthorized  State = "authorized"
	StateNotRequired State = "not_required"
	StateFailed      State = "failed"
)

// Kind は PaymentAuthorized の由来。
type Kind string

const (
	KindAuthorized  Kind = "authorized"
	KindNotRequired Kind = "not_required"
)

// Gateway は外部の決済代行。合計額しか受け付けない。この仕様の外にある。
type Gateway interface {
	Authorize(amount Money) error
}

// OrderConfirmed は、注文から受け取る金額の知らせ（注文の公開の契約に当たる）。
type OrderConfirmed struct {
	OrderID string
	Amount  Money
}

// PaymentAuthorized は公開の契約（版 1）。承認不要の 0 円も出す。
type PaymentAuthorized struct {
	OrderID string
	Amount  Money
	Kind    Kind
}

type Payment struct {
	orderID string
	amount  Money // OrderConfirmed の金額だけを持つ（INV-0101）
	state   State
}

func NewPayment(oc OrderConfirmed) *Payment {
	return &Payment{orderID: oc.OrderID, amount: oc.Amount, state: StateRequested}
}

func (p *Payment) State() State { return p.state }

// Authorize は、注文の金額と同じ額の承認を求める（INV-0101）。承認額は指定できない。
// 0 円のときは決済代行に承認を求めず、承認不要にする（INV-0102）。
func (p *Payment) Authorize(g Gateway) (PaymentAuthorized, error) {
	if p.state != StateRequested {
		return PaymentAuthorized{}, errors.New("決済は依頼済みの状態でなければならない")
	}
	if p.amount < 0 {
		return PaymentAuthorized{}, errors.New("承認額は 0 円以上")
	}
	if p.amount == 0 {
		p.state = StateNotRequired
		return PaymentAuthorized{OrderID: p.orderID, Amount: 0, Kind: KindNotRequired}, nil
	}
	if err := g.Authorize(p.amount); err != nil {
		p.state = StateFailed
		return PaymentAuthorized{}, err
	}
	p.state = StateAuthorized
	return PaymentAuthorized{OrderID: p.orderID, Amount: p.amount, Kind: KindAuthorized}, nil
}
