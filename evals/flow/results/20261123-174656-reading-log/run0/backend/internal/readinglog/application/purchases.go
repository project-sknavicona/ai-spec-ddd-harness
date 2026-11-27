package application

import (
	"context"

	"example.com/readinglog/internal/readinglog/domain"
)

// PurchaseRepository は、買った記録の保管の口。実装は infrastructure に置く。
type PurchaseRepository interface {
	BookExists(ctx context.Context, bookID int64) (bool, error)
	// Add は買った記録を保存する。
	Add(ctx context.Context, p domain.Purchase) (domain.Purchase, error)
}

// Purchases は、買った記録を残す。
type Purchases struct {
	repo PurchaseRepository
}

func NewPurchases(repo PurchaseRepository) *Purchases { return &Purchases{repo: repo} }

// Exists は、本が登録されているかを返す。買った記録は、登録されている本を指す（INV-0003）。
func (s *Purchases) Exists(ctx context.Context, bookID int64) (bool, error) {
	return s.repo.BookExists(ctx, bookID)
}

// Record は、本に買った記録を残す。本が無ければ ErrNotFound、入力が正しくなければ ErrInvalidInput。
func (s *Purchases) Record(ctx context.Context, bookID int64, date, place string, price int64) (domain.Purchase, error) {
	ok, err := s.repo.BookExists(ctx, bookID)
	if err != nil {
		return domain.Purchase{}, err
	}
	if !ok {
		return domain.Purchase{}, domain.ErrNotFound
	}
	p, err := domain.NewPurchase(bookID, date, place, price)
	if err != nil {
		return domain.Purchase{}, err
	}
	return s.repo.Add(ctx, p)
}
