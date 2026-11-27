// Package domain は読書履歴の業務の決まり（spec/contexts/main/model.yaml）を持つ。
package domain

import (
	"errors"
	"strings"
	"time"
)

// ErrInvalid は、受け付けない入力（400）を表す。
var ErrInvalid = errors.New("入力が正しくありません")

// ErrConflict は、今の状態ではできない操作（409）を表す。
var ErrConflict = errors.New("今の状態ではできない操作です")

// Money は税込みの円。整数で、0 以上（INV-0003）。
type Money int64

// Date は暦の日付（YYYY-MM-DD）。時刻とタイムゾーンは持たない。
type Date string

// Book は登録した 1 冊の書籍。
type Book struct {
	ID     int64  `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	ISBN   string `json:"isbn"`
}

// Purchase は買った記録。
type Purchase struct {
	ID     int64  `json:"id"`
	BookID int64  `json:"book_id"`
	Date   Date   `json:"date"`
	Place  string `json:"place"`
	Price  Money  `json:"price"`
}

// Note は学んだこと。
type Note struct {
	ID        int64  `json:"id"`
	ReadingID int64  `json:"reading_id"`
	Text      string `json:"text"`
}

// Reading は読んだ記録。
type Reading struct {
	ID       int64 `json:"id"`
	BookID   int64 `json:"book_id"`
	Started  Date  `json:"started"`
	Finished *Date `json:"finished"`
}

// ReadingView は、学んだことを付けた読んだ記録（本の表示で返す形）。
type ReadingView struct {
	Reading
	Notes []Note `json:"notes"`
}

// NewBook は INV-0001・INV-0006 に従って本を作る。id は付けない。
// 題名と著者は、前後の空白を取り除かずに保ち、空白だけを空とみなす。
func NewBook(title, author, isbn string) (Book, error) {
	if strings.TrimSpace(title) == "" || strings.TrimSpace(author) == "" {
		return Book{}, ErrInvalid
	}
	n, err := NormalizeISBN(isbn)
	if err != nil {
		return Book{}, err
	}
	return Book{Title: title, Author: author, ISBN: n}, nil
}

// NormalizeISBN は INV-0006 に従う。空は「無い」で、空のまま返す。
// ハイフンと空白を取り除き、10 桁か 13 桁でチェックディジットが合うものを、13 桁の数字にそろえて返す。
func NormalizeISBN(raw string) (string, error) {
	if raw == "" {
		return "", nil
	}
	s := strings.NewReplacer("-", "", " ", "").Replace(raw)
	switch len(s) {
	case 10:
		if !validISBN10(s) {
			return "", ErrInvalid
		}
		body := "978" + s[:9]
		return body + string(rune('0'+isbn13Check(body))), nil
	case 13:
		if !allDigits(s) || isbn13Check(s[:12]) != int(s[12]-'0') {
			return "", ErrInvalid
		}
		return s, nil
	}
	return "", ErrInvalid
}

func allDigits(s string) bool {
	for _, c := range s {
		if c < '0' || c > '9' {
			return false
		}
	}
	return s != ""
}

func validISBN10(s string) bool {
	if !allDigits(s[:9]) {
		return false
	}
	sum := 0
	for i := 0; i < 9; i++ {
		sum += int(s[i]-'0') * (10 - i)
	}
	switch last := s[9]; {
	case last == 'X' || last == 'x':
		sum += 10
	case last >= '0' && last <= '9':
		sum += int(last - '0')
	default:
		return false
	}
	return sum%11 == 0
}

// isbn13Check は、先頭 12 桁からチェックディジットを求める。
func isbn13Check(body string) int {
	sum := 0
	for i := 0; i < 12; i++ {
		d := int(body[i] - '0')
		if i%2 == 1 {
			d *= 3
		}
		sum += d
	}
	return (10 - sum%10) % 10
}

// ParseDate は YYYY-MM-DD の暦の日付だけを受け付ける。時刻やタイムゾーンは受け付けない。
func ParseDate(s string) (Date, error) {
	if len(s) != 10 {
		return "", ErrInvalid
	}
	if _, err := time.Parse("2006-01-02", s); err != nil {
		return "", ErrInvalid
	}
	return Date(s), nil
}

// NewPurchase は INV-0003 に従って買った記録を作る。id は付けない。
// 日付は必須、金額は 0 以上の整数の円、場所は空白だけでも空でもない。未来の日付も許す。
func NewPurchase(bookID int64, date string, place string, price int64) (Purchase, error) {
	d, err := ParseDate(date)
	if err != nil {
		return Purchase{}, err
	}
	if strings.TrimSpace(place) == "" || price < 0 {
		return Purchase{}, ErrInvalid
	}
	return Purchase{BookID: bookID, Date: d, Place: place, Price: Money(price)}, nil
}

// NewReading は INV-0004 に従って読んだ記録を作る。id は付けない。
// 読み始めた日は必須。読み終えた日は、無い（nil）か、読み始めた日以降（同じ日も可）。未来の日付も許す。
func NewReading(bookID int64, started string, finished *string) (Reading, error) {
	st, err := ParseDate(started)
	if err != nil {
		return Reading{}, err
	}
	r := Reading{BookID: bookID, Started: st}
	if finished != nil {
		fin, err := ParseDate(*finished)
		if err != nil || fin < st {
			return Reading{}, ErrInvalid
		}
		r.Finished = &fin
	}
	return r, nil
}

// Finish は、読み終えていない読んだ記録に読み終えた日を入れる（INV-0004）。
// すでに入っていれば、送られた日付が何であっても ErrConflict。入っていなければ、日付を確かめる。
func (r Reading) Finish(finished *string) (Reading, error) {
	if r.Finished != nil {
		return r, ErrConflict
	}
	if finished == nil {
		return r, ErrInvalid
	}
	fin, err := ParseDate(*finished)
	if err != nil || fin < r.Started {
		return r, ErrInvalid
	}
	r.Finished = &fin
	return r, nil
}

// NewNote は INV-0005 に従って学んだことを作る。文章は空白だけでも空でもない。
func NewNote(readingID int64, text string) (Note, error) {
	if strings.TrimSpace(text) == "" {
		return Note{}, ErrInvalid
	}
	return Note{ReadingID: readingID, Text: text}, nil
}

// YearlyStats は 1 年分の集計。記録からその都度求める値で、保存しない（POL-0001）。
type YearlyStats struct {
	Year             int   `json:"year"`
	BooksFinished    int   `json:"books_finished"`
	ReadingsFinished int   `json:"readings_finished"`
	Spent            Money `json:"spent"`
}

// ParseYear は、1000 から 9999 までの 4 桁の整数の年だけを受け付ける。
func ParseYear(s string) (int, error) {
	if len(s) != 4 || !allDigits(s) {
		return 0, ErrInvalid
	}
	y := 0
	for _, c := range s {
		y = y*10 + int(c-'0')
	}
	if y < 1000 {
		return 0, ErrInvalid
	}
	return y, nil
}
