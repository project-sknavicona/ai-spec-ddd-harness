package application

import (
	"context"

	"example.com/readinglog/internal/readinglog/domain"
)

// BookRepository は、本の保管の口。実装は infrastructure に置く。
type BookRepository interface {
	// Create は本を保存する。同じ ISBN の本があれば ErrISBNDuplicate を返す。
	Create(ctx context.Context, b domain.Book) (domain.Book, error)
	List(ctx context.Context) ([]domain.Book, error)
	// Detail は本に買った記録と読んだ記録を足して返す。無ければ ErrNotFound。
	Detail(ctx context.Context, id int64) (domain.BookDetail, error)
	// FindByISBN は、13 桁の ISBN の本を探す。
	FindByISBN(ctx context.Context, isbn domain.Isbn) (domain.Book, bool, error)
	// HasRecords は、買った記録か読んだ記録がある本かを返す。
	HasRecords(ctx context.Context, bookID int64) (bool, error)
	// Delete は本を消す。無ければ ErrNotFound。
	Delete(ctx context.Context, id int64) error
}

// Books は、本の登録・一覧・詳細・削除をまとめる。
type Books struct {
	repo BookRepository
}

func NewBooks(repo BookRepository) *Books { return &Books{repo: repo} }

// Register は、本を登録する（INV-0001）。同じ ISBN の本は、二重に登録しない。
func (s *Books) Register(ctx context.Context, title, author, isbn string) (domain.Book, error) {
	b, err := domain.NewBook(title, author, isbn)
	if err != nil {
		return domain.Book{}, err
	}
	if b.ISBN != "" {
		if _, found, err := s.repo.FindByISBN(ctx, b.ISBN); err != nil {
			return domain.Book{}, err
		} else if found {
			return domain.Book{}, domain.ErrISBNDuplicate
		}
	}
	return s.repo.Create(ctx, b)
}

func (s *Books) List(ctx context.Context) ([]domain.Book, error) {
	return s.repo.List(ctx)
}

func (s *Books) Detail(ctx context.Context, id int64) (domain.BookDetail, error) {
	return s.repo.Detail(ctx, id)
}

// Delete は、本を消す（INV-0002）。買った記録か読んだ記録がある本は、ErrConflict で断る。
// 買った記録・読んだ記録は別の集約なので、ここで確かめる。
func (s *Books) Delete(ctx context.Context, id int64) error {
	if _, err := s.repo.Detail(ctx, id); err != nil {
		return err
	}
	has, err := s.repo.HasRecords(ctx, id)
	if err != nil {
		return err
	}
	if has {
		return domain.ErrConflict
	}
	return s.repo.Delete(ctx, id)
}
