package application

import (
	"context"

	"example.com/readinglog/internal/readinglog/domain"
)

// ReadingRepository は、読んだ記録・学んだことの保管の口。実装は infrastructure に置く。
type ReadingRepository interface {
	BookExists(ctx context.Context, bookID int64) (bool, error)
	AddReading(ctx context.Context, r domain.Reading) (domain.Reading, error)
	// GetReading は読んだ記録を返す（学んだことは含めない）。無ければ ErrNotFound。
	GetReading(ctx context.Context, id int64) (domain.Reading, error)
	// SaveFinished は、読書中の記録に読み終えた日を入れる。すでに読み終えていれば ErrConflict。
	SaveFinished(ctx context.Context, id int64, finished domain.CalendarDate) error
	AddNote(ctx context.Context, n domain.Note) (domain.Note, error)
}

// Readings は、読んだ記録を残し、読み終えた日を入れ、学んだことを足す。
type Readings struct {
	repo ReadingRepository
}

func NewReadings(repo ReadingRepository) *Readings { return &Readings{repo: repo} }

// BookExists は、本が登録されているかを返す。読んだ記録は、登録されている本を指す（INV-0004）。
func (s *Readings) BookExists(ctx context.Context, bookID int64) (bool, error) {
	return s.repo.BookExists(ctx, bookID)
}

// Exists は、読んだ記録があるかを返す。
func (s *Readings) Exists(ctx context.Context, id int64) (bool, error) {
	_, err := s.repo.GetReading(ctx, id)
	if err == domain.ErrNotFound {
		return false, nil
	}
	return err == nil, err
}

// Start は、本に読んだ記録を残す。finished が nil なら読書中。
func (s *Readings) Start(ctx context.Context, bookID int64, started string, finished *string) (domain.Reading, error) {
	ok, err := s.repo.BookExists(ctx, bookID)
	if err != nil {
		return domain.Reading{}, err
	}
	if !ok {
		return domain.Reading{}, domain.ErrNotFound
	}
	r, err := domain.NewReading(bookID, started, finished)
	if err != nil {
		return domain.Reading{}, err
	}
	return s.repo.AddReading(ctx, r)
}

// Finish は、読書中の記録に読み終えた日を入れる。
// 失敗の優先順：記録が無ければ ErrNotFound、読み終えた記録なら ErrConflict、日付が正しくなければ ErrInvalidInput。
func (s *Readings) Finish(ctx context.Context, id int64, finished string) (domain.Reading, error) {
	r, err := s.repo.GetReading(ctx, id)
	if err != nil {
		return domain.Reading{}, err
	}
	r, err = r.Finish(finished)
	if err != nil {
		return domain.Reading{}, err
	}
	if err := s.repo.SaveFinished(ctx, id, *r.Finished); err != nil {
		return domain.Reading{}, err
	}
	return r, nil
}

// AddNote は、読んだ記録に学んだことを足す。読書中にも読み終えた記録にも足せる（INV-0006）。
func (s *Readings) AddNote(ctx context.Context, readingID int64, text string) (domain.Note, error) {
	if _, err := s.repo.GetReading(ctx, readingID); err != nil {
		return domain.Note{}, err
	}
	n, err := domain.NewNote(readingID, text)
	if err != nil {
		return domain.Note{}, err
	}
	return s.repo.AddNote(ctx, n)
}
