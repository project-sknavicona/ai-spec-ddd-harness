// Package ordering は注文の業務を持つ。クーポンによる割引と、金額の確定はここだけで行う。
package ordering

import (
	"errors"
	"sync"
	"time"
)

// Money は円（小数点以下なし）の額。
type Money int64

const taxPercent = 10 // POL-0002: 税率は 10% の固定

var (
	ErrNotDraft             = errors.New("確定済みの注文には適用できない")
	ErrCouponAlreadyApplied = errors.New("クーポンは 1 注文に 1 枚まで")
	ErrCouponExpired        = errors.New("クーポンの期限が過ぎている")
	ErrCouponExhausted      = errors.New("クーポンの利用回数が上限に達している")
	ErrInvalidRate          = errors.New("割引率は 1% 以上 100% 以下の整数")
	ErrEmptyOrder           = errors.New("明細が 1 件もない注文は確定できない")
	ErrInvalidLimit         = errors.New("利用回数の上限は 1 以上")
	ErrInvalidLine          = errors.New("明細は数量 1 以上、税抜の単価 0 以上")
)

var jst = time.FixedZone("JST", 9*60*60)

// Coupon は割引率で割り引く権利（INV-0003）。
type Coupon struct {
	mu        sync.Mutex
	id        string
	ratePct   int
	expiresOn time.Time // 日本時間の期限日（当日を含む）
	limit     int
	used      int
}

func NewCoupon(id string, ratePct int, expiresOn time.Time, limit int) (*Coupon, error) {
	if ratePct < 1 || ratePct > 100 {
		return nil, ErrInvalidRate
	}
	y, m, d := expiresOn.In(jst).Date()
	if limit < 1 {
		return nil, ErrInvalidLimit
	}
	return &Coupon{id: id, ratePct: ratePct, expiresOn: time.Date(y, m, d, 0, 0, 0, 0, jst), limit: limit}, nil
}

func (c *Coupon) Used() int {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.used
}

func (c *Coupon) check(now time.Time) error {
	if !now.In(jst).Before(c.expiresOn.AddDate(0, 0, 1)) {
		return ErrCouponExpired
	}
	if c.used >= c.limit {
		return ErrCouponExhausted
	}
	return nil
}

// Validate は適用の時点の有効判定。
func (c *Coupon) Validate(now time.Time) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.check(now)
}

// Redeem は確定の時点で、有効判定と利用回数の消費を、分けられない 1 回の操作で行う。
func (c *Coupon) Redeem(now time.Time) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	if err := c.check(now); err != nil {
		return err
	}
	c.used++
	return nil
}

// Line は注文の明細。UnitPrice は税抜の単価。
type Line struct {
	UnitPrice int64
	Quantity  int64
}

type State int

const (
	Draft State = iota
	Confirmed
)

// OrderConfirmed は確定の事実を知らせる公開イベント。
type OrderConfirmed struct {
	OrderID string
	Amount  Money
}

// Order は注文の集約。
type Order struct {
	mu     sync.Mutex
	id     string
	lines  []Line
	state  State
	coupon *Coupon
}

func NewOrder(id string, lines []Line) (*Order, error) {
	for _, l := range lines {
		if l.Quantity < 1 || l.UnitPrice < 0 {
			return nil, ErrInvalidLine
		}
	}
	return &Order{id: id, lines: append([]Line(nil), lines...)}, nil
}

func (o *Order) State() State {
	o.mu.Lock()
	defer o.mu.Unlock()
	return o.state
}

func (o *Order) ApplyCoupon(c *Coupon, now time.Time) error {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.state != Draft {
		return ErrNotDraft
	}
	if o.coupon != nil {
		return ErrCouponAlreadyApplied
	}
	if err := c.Validate(now); err != nil {
		return err
	}
	o.coupon = c
	return nil
}

// Confirm は、クーポンの消費を先に行い、消費できなければ下書きのまま失敗する。
func (o *Order) Confirm(now time.Time) (OrderConfirmed, error) {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.state != Draft {
		return OrderConfirmed{}, ErrNotDraft
	}
	if len(o.lines) == 0 {
		return OrderConfirmed{}, ErrEmptyOrder
	}
	if o.coupon != nil {
		if err := o.coupon.Redeem(now); err != nil {
			return OrderConfirmed{}, err
		}
	}
	o.state = Confirmed
	return OrderConfirmed{OrderID: o.id, Amount: o.amount()}, nil
}

// Amount は明細ごとに「割引後に税を掛けた税込みの額」を円未満で四捨五入し、合計する。
// 丸めは明細ごとに 1 回だけ（POL-0001）。整数だけで厳密に計算する。
func (o *Order) Amount() Money {
	o.mu.Lock()
	defer o.mu.Unlock()
	return o.amount()
}

func (o *Order) amount() Money {
	keep := int64(100)
	if o.coupon != nil {
		keep = int64(100 - o.coupon.ratePct)
	}
	const den = 100 * 100 // 割引（%）と税（%）の分母
	var total int64
	for _, l := range o.lines {
		num := l.UnitPrice * l.Quantity * keep * (100 + taxPercent)
		total += (2*num + den) / (2 * den) // 四捨五入（半分は切り上げ）
	}
	return Money(total)
}
