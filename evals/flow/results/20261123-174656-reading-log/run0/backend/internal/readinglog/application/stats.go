package application

import (
	"context"

	"example.com/readinglog/internal/readinglog/domain"
)

// StatsRepository は、年ごとの集計の元になる記録を、毎回数える口。実装は infrastructure に置く。
type StatsRepository interface {
	Yearly(ctx context.Context, year domain.Year) (domain.YearlyStats, error)
}

// Stats は、年ごとの集計を返す。
type Stats struct {
	repo StatsRepository
}

func NewStats(repo StatsRepository) *Stats { return &Stats{repo: repo} }

// Yearly は、年（4 桁の数字の文字列）の集計を、記録から計算して返す。年が正しくなければ ErrInvalidInput。
func (s *Stats) Yearly(ctx context.Context, year string) (domain.YearlyStats, error) {
	y, err := domain.NewYear(year)
	if err != nil {
		return domain.YearlyStats{}, err
	}
	return s.repo.Yearly(ctx, y)
}
