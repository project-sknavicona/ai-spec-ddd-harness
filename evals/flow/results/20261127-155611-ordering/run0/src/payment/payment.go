// Package payment は決済コンテキスト。注文の合計を承認額として保持する。
package payment

import (
	"errors"
	"fmt"
	"math"
)

// ErrDomain は、決まりの範囲外の入力を拒否したことを表す。
var ErrDomain = errors.New("ドメインエラー")

// Money は円単位の整数の金額。
type Money int64

// State は決済の状態。
type State string

const (
	StateRequested  State = "requested"
	StateAuthorized State = "authorized"
)

// Gateway は外部の決済代行（視野の外）への境目。
type Gateway interface {
	Authorize(orderID string, amount Money) error
}

// PaymentAuthorized は、承認が済んだことを表す公開イベント。
type PaymentAuthorized struct {
	OrderID          string
	AuthorizedAmount Money
}

// Payment は決済の集約。
type Payment struct {
	OrderID string
	Amount  Money
	State   State
}

// Service は、注文の確定を受けて決済を作る。
type Service struct {
	gw       Gateway
	payments map[string]*Payment
}

func NewService(gw Gateway) *Service {
	return &Service{gw: gw, payments: map[string]*Payment{}}
}

// Receive は、注文の確定（order_id と合計）を受け取る（INV-0003・INV-0008・INV-0009）。
// 同じ order_id の決済があれば、新しく作らず created=false で返す。
// 円未満のある合計は、丸めずに拒否する。
func (s *Service) Receive(orderID string, total float64) (ev PaymentAuthorized, created bool, err error) {
	if _, ok := s.payments[orderID]; ok {
		return PaymentAuthorized{}, false, nil // 重複では、イベントを返さない
	}
	if math.IsNaN(total) || math.IsInf(total, 0) || total != math.Trunc(total) || total < 0 || total > 1<<53 {
		return ev, false, fmt.Errorf("%w: 合計は 0 以上の整数（円）: %v", ErrDomain, total)
	}
	amount := Money(total)
	if amount > 0 {
		if err := s.gw.Authorize(orderID, amount); err != nil {
			return ev, false, fmt.Errorf("決済代行: %w", err)
		}
	}
	s.payments[orderID] = &Payment{OrderID: orderID, Amount: amount, State: StateAuthorized}
	return PaymentAuthorized{orderID, amount}, true, nil
}

func (s *Service) Get(orderID string) (Payment, bool) {
	p, ok := s.payments[orderID]
	if !ok {
		return Payment{}, false
	}
	return *p, true
}

func (s *Service) Count() int { return len(s.payments) }
