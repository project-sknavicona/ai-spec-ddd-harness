// Package payment は決済の業務を持つ。金額は ordering が確定した額をそのまま使い、丸め直さない。
package payment

import "errors"

var ErrNegativeAmount = errors.New("請求額が負になることはない")

// Money は円（小数点以下なし）の額。
type Money int64

// Gateway は外部の決済代行（視野外）への接点。
type Gateway interface {
	Authorize(orderID string, amount Money) error
}

// PaymentCompleted は決済の完了を知らせる公開イベント。
type PaymentCompleted struct {
	OrderID string
	Amount  Money
}

// Payment は決済の集約。完了は決済代行の応答（0 円のときは、金額が 0 円であること）の記録で、金額は変えない。
type Payment struct {
	OrderID   string
	Amount    Money
	Completed bool
}

// Request は確定した注文の金額で決済する。0 円のときは決済代行を呼ばずに完了とする（INV-0005）。
func Request(orderID string, amount Money, gw Gateway) (PaymentCompleted, error) {
	p := Payment{OrderID: orderID, Amount: amount}
	if p.Amount < 0 {
		return PaymentCompleted{}, ErrNegativeAmount
	}
	if p.Amount > 0 {
		if err := gw.Authorize(p.OrderID, p.Amount); err != nil {
			return PaymentCompleted{}, err
		}
	}
	p.Completed = true
	return PaymentCompleted{OrderID: p.OrderID, Amount: p.Amount}, nil
}
