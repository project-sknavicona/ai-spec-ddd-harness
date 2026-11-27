package domain

import (
	"strings"
	"unicode/utf8"
)

const MaxTextLen = 200

// Book は、利用者が記録する 1 冊の本。ISBN は、無ければ空の文字列。
type Book struct {
	ID     int64
	Title  string
	Author string
	ISBN   Isbn
}

// NewBook は、入力から本を作る。題名・著者は前後の空白を除いて 1〜200 文字。
// isbn は、空なら ISBN なし。あれば検査して 13 桁にする。
func NewBook(title, author, isbn string) (Book, error) {
	title = strings.TrimSpace(title)
	author = strings.TrimSpace(author)
	if !validText(title, MaxTextLen) || !validText(author, MaxTextLen) {
		return Book{}, ErrInvalidInput
	}
	b := Book{Title: title, Author: author}
	if isbn != "" {
		n, err := NormalizeISBN(isbn)
		if err != nil {
			return Book{}, err
		}
		b.ISBN = n
	}
	return b, nil
}

func validText(s string, max int) bool {
	n := utf8.RuneCountInString(s)
	return n >= 1 && n <= max
}

// Purchase は、買った記録。書いたら変えず、消さない（INV-0003）。
type Purchase struct {
	ID     int64
	BookID int64
	Date   CalendarDate
	Place  string
	Price  Money
}

// NewPurchase は、入力から買った記録を作る。場所は前後の空白を除いて 1〜200 文字。
// 日付・金額は、CalendarDate・Money の規約で検査する。
func NewPurchase(bookID int64, date, place string, price int64) (Purchase, error) {
	d, err := NewCalendarDate(date)
	if err != nil {
		return Purchase{}, err
	}
	place = strings.TrimSpace(place)
	if !validText(place, MaxTextLen) {
		return Purchase{}, ErrInvalidInput
	}
	m, err := NewMoney(price)
	if err != nil {
		return Purchase{}, err
	}
	return Purchase{BookID: bookID, Date: d, Place: place, Price: m}, nil
}

// MaxNoteLen は、学んだことの文章の長さの上限（文字数）。
const MaxNoteLen = 5000

// Note は、読んだ記録に付いた学んだこと。書いたら変えず、消さない（INV-0006）。
type Note struct {
	ID        int64
	ReadingID int64
	Text      string
}

// NewNote は、入力から学んだことを作る。文章は前後の空白を除いて 1〜5000 文字。
func NewNote(readingID int64, text string) (Note, error) {
	text = strings.TrimSpace(text)
	if !validText(text, MaxNoteLen) {
		return Note{}, ErrInvalidInput
	}
	return Note{ReadingID: readingID, Text: text}, nil
}

// Reading は、読んだ記録。Finished が nil なら読書中（in_progress）、あれば読み終えた（finished）。
type Reading struct {
	ID       int64
	BookID   int64
	Started  CalendarDate
	Finished *CalendarDate
	Notes    []Note
}

// NewReading は、入力から読んだ記録を作る（INV-0005）。finished が nil なら読書中。
// 読み終えた日は、読み始めた日以後でなければならない。
func NewReading(bookID int64, started string, finished *string) (Reading, error) {
	s, err := NewCalendarDate(started)
	if err != nil {
		return Reading{}, err
	}
	r := Reading{BookID: bookID, Started: s}
	if finished != nil {
		f, err := NewCalendarDate(*finished)
		if err != nil || f < s {
			return Reading{}, ErrInvalidInput
		}
		r.Finished = &f
	}
	return r, nil
}

// Finish は、読書中の記録に読み終えた日を入れる（INV-0005）。
// すでに読み終えた記録は、日付の検査より先に ErrConflict で断る。
func (r Reading) Finish(finished string) (Reading, error) {
	if r.Finished != nil {
		return Reading{}, ErrConflict
	}
	f, err := NewCalendarDate(finished)
	if err != nil || f < r.Started {
		return Reading{}, ErrInvalidInput
	}
	r.Finished = &f
	return r, nil
}

// BookDetail は、本に買った記録と読んだ記録を足した、読み取り用の形。
type BookDetail struct {
	Book
	Purchases []Purchase
	Readings  []Reading
}
