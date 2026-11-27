package domain

import "time"

// Money は、円の整数の金額（値オブジェクト）。0 以上 MaxMoney 以下。
type Money int64

const MaxMoney Money = 100000000

// NewMoney は、金額を検査して作る。範囲外は ErrInvalidInput。
func NewMoney(n int64) (Money, error) {
	if n < 0 || Money(n) > MaxMoney {
		return 0, ErrInvalidInput
	}
	return Money(n), nil
}

// CalendarDate は、YYYY-MM-DD の暦日（値オブジェクト）。年は 0001〜9999。時刻・タイムゾーンは持たない。
type CalendarDate string

// NewCalendarDate は、暦日を検査して作る。形が違う、暦に無い日、年が範囲外のときは ErrInvalidInput。
func NewCalendarDate(s string) (CalendarDate, error) {
	if len(s) != 10 || s[4] != '-' || s[7] != '-' {
		return "", ErrInvalidInput
	}
	for i := 0; i < len(s); i++ {
		if i == 4 || i == 7 {
			continue
		}
		if s[i] < '0' || s[i] > '9' {
			return "", ErrInvalidInput
		}
	}
	t, err := time.Parse("2006-01-02", s)
	if err != nil || t.Year() < 1 || t.Year() > 9999 {
		return "", ErrInvalidInput
	}
	return CalendarDate(s), nil
}
