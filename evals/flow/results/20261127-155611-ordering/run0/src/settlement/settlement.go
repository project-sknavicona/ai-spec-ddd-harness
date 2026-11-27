// Package settlement は精算コンテキスト。承認額をそのまま精算額として保持する。
package settlement

import (
	"errors"
	"fmt"
	"math"
)

// ErrDomain は、決まりの範囲外の入力を拒否したことを表す。
var ErrDomain = errors.New("ドメインエラー")

// Money は円単位の整数の金額。
type Money int64

// State は精算の状態。
type State string

const (
	StatePending State = "pending"
	StateSettled State = "settled"
)

// Settled は、精算が済んだことを表すイベント。
type Settled struct {
	OrderID string
	Amount  Money
}

// Settlement は精算の集約。
type Settlement struct {
	OrderID string
	Amount  Money
	State   State
}

// Service は、決済の承認を受けて精算を作る。
type Service struct {
	settlements map[string]*Settlement
}

func NewService() *Service {
	return &Service{settlements: map[string]*Settlement{}}
}

// Receive は、承認（order_id と承認額）を受け取る（INV-0004・INV-0010）。
// 承認額は整数だけを受け付けるので、1 円未満の切り捨ては値を変えない。手数料などは引かない。
// 同じ order_id の精算があれば、新しく作らず created=false で返す。
func (s *Service) Receive(orderID string, authorized float64) (ev Settled, created bool, err error) {
	if _, ok := s.settlements[orderID]; ok {
		return Settled{}, false, nil // 重複では、イベントを返さない
	}
	if math.IsNaN(authorized) || math.IsInf(authorized, 0) || authorized != math.Trunc(authorized) || authorized < 0 || authorized > 1<<53 {
		return ev, false, fmt.Errorf("%w: 承認額は 0 以上の整数（円）: %v", ErrDomain, authorized)
	}
	st := &Settlement{OrderID: orderID, Amount: Money(authorized), State: StateSettled}
	s.settlements[orderID] = st
	return Settled{orderID, st.Amount}, true, nil
}

func (s *Service) Get(orderID string) (Settlement, bool) {
	st, ok := s.settlements[orderID]
	if !ok {
		return Settlement{}, false
	}
	return *st, true
}

func (s *Service) Count() int { return len(s.settlements) }
