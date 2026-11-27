package domain

import "strconv"

// Year は、集計の暦年。4 桁の数字の 0001〜9999。
type Year int

// NewYear は、年の文字列（4 桁の数字だけ）から年を作る。それ以外は ErrInvalidInput。
func NewYear(s string) (Year, error) {
	if len(s) != 4 {
		return 0, ErrInvalidInput
	}
	for i := 0; i < 4; i++ {
		if s[i] < '0' || s[i] > '9' {
			return 0, ErrInvalidInput
		}
	}
	n, err := strconv.Atoi(s)
	if err != nil || n < 1 {
		return 0, ErrInvalidInput
	}
	return Year(n), nil
}

// Prefix は、暦日（YYYY-MM-DD）がこの年かを調べるための先頭の 4 桁（ゼロ埋め）。
func (y Year) Prefix() string {
	s := strconv.Itoa(int(y))
	for len(s) < 4 {
		s = "0" + s
	}
	return s
}

// YearlyStats は、ある年の集計（POL-0001）。保存せず、記録から毎回計算する。
//   - BooksFinished：その年に読み終えた日がある読んだ記録の、本の重複を除いた数
//   - ReadingsFinished：その年に読み終えた日がある読んだ記録の数（読書中は数えない）
//   - Spent：その年に買った日がある買った記録の金額の和
type YearlyStats struct {
	Year             Year
	BooksFinished    int
	ReadingsFinished int
	Spent            Money
}
