// Package settlement は精算の業務を持つ。
package settlement

// Money は精算額（円）。決済の承認額を受け取り、1 円未満を切り捨てた額。
type Money int

// State は精算の状態。
type State int

const (
	Pending State = iota
	Settled
)

// Settlement は精算の集約。
type Settlement struct {
	state  State
	amount Money
}

// New は未精算の精算を作る。
func New() *Settlement { return &Settlement{} }

// Settle は、決済の承認額を精算する。
// 受け取る額は円の整数なので、1 円未満の切り捨てでも変わらない（TR-0002）。
func (s *Settlement) Settle(approved Money) error {
	s.state = Settled
	s.amount = approved
	return nil
}

// Amount は精算額を返す。
func (s *Settlement) Amount() Money { return s.amount }

// State は精算の状態を返す。
func (s *Settlement) State() State { return s.state }
