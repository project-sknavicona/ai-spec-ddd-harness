// Package payment は決済の業務（承認）を持つ。
package payment

// Money は決済の承認額（円）。注文が確定した税込み額の合計を受け取り、四捨五入した額。
type Money int

// State は決済の状態。
type State int

const (
	Requested State = iota
	Authorized
)

// Payment は決済の集約。
type Payment struct {
	state    State
	approved Money
}

// New は要求中の決済を作る。
func New() *Payment { return &Payment{} }

// Authorize は、注文が確定した税込み額の合計を承認する。
// 受け取る額は円の整数なので、四捨五入しても変わらない（TR-0001）。
func (p *Payment) Authorize(amount Money) error {
	p.state = Authorized
	p.approved = amount
	return nil
}

// Approved は承認額を返す。
func (p *Payment) Approved() Money { return p.approved }

// State は決済の状態を返す。
func (p *Payment) State() State { return p.state }
