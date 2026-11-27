// Package store は SQLite（ファイル 1 つ）への保存を受け持つ。
package store

import (
	"database/sql"
	"errors"
	"strconv"

	"example.com/readinglog/internal/domain"
	_ "modernc.org/sqlite"
)

var (
	// ErrNotFound は、無いもの（404）を表す。
	ErrNotFound = errors.New("見つかりません")
	// ErrHasRecords は、記録のある本は消せない（409、INV-0002）を表す。
	ErrHasRecords = errors.New("記録のある本は削除できません")
)

// Store は SQLite への入口。
type Store struct{ db *sql.DB }

const schema = `
CREATE TABLE IF NOT EXISTS books (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  author TEXT NOT NULL,
  isbn TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS purchases (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  book_id INTEGER NOT NULL REFERENCES books(id),
  date TEXT NOT NULL,
  place TEXT NOT NULL,
  price INTEGER NOT NULL CHECK (price >= 0)
);
CREATE TABLE IF NOT EXISTS readings (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  book_id INTEGER NOT NULL REFERENCES books(id),
  started TEXT NOT NULL,
  finished TEXT
);
CREATE TABLE IF NOT EXISTS notes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  reading_id INTEGER NOT NULL REFERENCES readings(id),
  text TEXT NOT NULL
);`

// Open は dbPath の SQLite を開き、表が無ければ作る。
func Open(dbPath string) (*Store, error) {
	db, err := sql.Open("sqlite", "file:"+dbPath+"?_pragma=foreign_keys(1)&_pragma=busy_timeout(5000)")
	if err != nil {
		return nil, err
	}
	db.SetMaxOpenConns(1)
	if _, err := db.Exec(schema); err != nil {
		db.Close()
		return nil, err
	}
	return &Store{db: db}, nil
}

// Close は接続を閉じる。
func (s *Store) Close() error { return s.db.Close() }

// CreateBook は本を保存し、id を付けて返す。
func (s *Store) CreateBook(b domain.Book) (domain.Book, error) {
	res, err := s.db.Exec(`INSERT INTO books(title, author, isbn) VALUES (?, ?, ?)`, b.Title, b.Author, b.ISBN)
	if err != nil {
		return domain.Book{}, err
	}
	b.ID, err = res.LastInsertId()
	return b, err
}

// ListBooks は本を id の小さい順に返す。無ければ空の配列。
func (s *Store) ListBooks() ([]domain.Book, error) {
	rows, err := s.db.Query(`SELECT id, title, author, isbn FROM books ORDER BY id`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	books := []domain.Book{}
	for rows.Next() {
		var b domain.Book
		if err := rows.Scan(&b.ID, &b.Title, &b.Author, &b.ISBN); err != nil {
			return nil, err
		}
		books = append(books, b)
	}
	return books, rows.Err()
}

// GetBook は本を 1 冊返す。
func (s *Store) GetBook(id int64) (domain.Book, error) {
	var b domain.Book
	err := s.db.QueryRow(`SELECT id, title, author, isbn FROM books WHERE id = ?`, id).
		Scan(&b.ID, &b.Title, &b.Author, &b.ISBN)
	if errors.Is(err, sql.ErrNoRows) {
		return domain.Book{}, ErrNotFound
	}
	return b, err
}

// DeleteBook は、買った記録も読んだ記録も無い本だけを消す（INV-0002）。
func (s *Store) DeleteBook(id int64) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()
	var n int
	if err := tx.QueryRow(`SELECT COUNT(*) FROM books WHERE id = ?`, id).Scan(&n); err != nil {
		return err
	}
	if n == 0 {
		return ErrNotFound
	}
	if err := tx.QueryRow(`SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?) + (SELECT COUNT(*) FROM readings WHERE book_id = ?)`, id, id).Scan(&n); err != nil {
		return err
	}
	if n > 0 {
		return ErrHasRecords
	}
	if _, err := tx.Exec(`DELETE FROM books WHERE id = ?`, id); err != nil {
		return err
	}
	return tx.Commit()
}

// Purchases は本の買った記録を、日付の古い順（同じ日は id の小さい順）に返す。
func (s *Store) Purchases(bookID int64) ([]domain.Purchase, error) {
	rows, err := s.db.Query(`SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ? ORDER BY date, id`, bookID)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := []domain.Purchase{}
	for rows.Next() {
		var p domain.Purchase
		if err := rows.Scan(&p.ID, &p.BookID, &p.Date, &p.Place, &p.Price); err != nil {
			return nil, err
		}
		out = append(out, p)
	}
	return out, rows.Err()
}

// Readings は本の読んだ記録を、読み始めた日の古い順（同じ日は id の小さい順）に、学んだことを付けて返す。
func (s *Store) Readings(bookID int64) ([]domain.ReadingView, error) {
	rows, err := s.db.Query(`SELECT id, book_id, started, finished FROM readings WHERE book_id = ? ORDER BY started, id`, bookID)
	if err != nil {
		return nil, err
	}
	out := []domain.ReadingView{}
	for rows.Next() {
		var r domain.ReadingView
		var fin sql.NullString
		if err := rows.Scan(&r.ID, &r.BookID, &r.Started, &fin); err != nil {
			rows.Close()
			return nil, err
		}
		if fin.Valid {
			v := domain.Date(fin.String)
			r.Finished = &v
		}
		r.Notes = []domain.Note{}
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		rows.Close()
		return nil, err
	}
	rows.Close()
	for i := range out {
		nrows, err := s.db.Query(`SELECT id, reading_id, text FROM notes WHERE reading_id = ? ORDER BY id`, out[i].ID)
		if err != nil {
			return nil, err
		}
		for nrows.Next() {
			var n domain.Note
			if err := nrows.Scan(&n.ID, &n.ReadingID, &n.Text); err != nil {
				nrows.Close()
				return nil, err
			}
			out[i].Notes = append(out[i].Notes, n)
		}
		nrows.Close()
	}
	return out, nil
}

// CreatePurchase は、本に買った記録を付けて、id を付けて返す。本が無ければ ErrNotFound。
func (s *Store) CreatePurchase(p domain.Purchase) (domain.Purchase, error) {
	if _, err := s.GetBook(p.BookID); err != nil {
		return domain.Purchase{}, err
	}
	res, err := s.db.Exec(`INSERT INTO purchases(book_id, date, place, price) VALUES (?, ?, ?, ?)`, p.BookID, p.Date, p.Place, p.Price)
	if err != nil {
		return domain.Purchase{}, err
	}
	p.ID, err = res.LastInsertId()
	return p, err
}

// CreateReading は、本に読んだ記録を付けて、id を付けて返す。本が無ければ ErrNotFound。
func (s *Store) CreateReading(r domain.Reading) (domain.Reading, error) {
	if _, err := s.GetBook(r.BookID); err != nil {
		return domain.Reading{}, err
	}
	res, err := s.db.Exec(`INSERT INTO readings(book_id, started, finished) VALUES (?, ?, ?)`, r.BookID, r.Started, r.Finished)
	if err != nil {
		return domain.Reading{}, err
	}
	r.ID, err = res.LastInsertId()
	return r, err
}

// GetReading は読んだ記録を 1 件返す（学んだことは付けない）。
func (s *Store) GetReading(id int64) (domain.Reading, error) {
	var r domain.Reading
	var fin sql.NullString
	err := s.db.QueryRow(`SELECT id, book_id, started, finished FROM readings WHERE id = ?`, id).Scan(&r.ID, &r.BookID, &r.Started, &fin)
	if errors.Is(err, sql.ErrNoRows) {
		return domain.Reading{}, ErrNotFound
	}
	if fin.Valid {
		v := domain.Date(fin.String)
		r.Finished = &v
	}
	return r, err
}

// SetFinished は、読み終えていない読んだ記録に読み終えた日を入れる。すでに入っていれば ErrConflict。
func (s *Store) SetFinished(id int64, finished domain.Date) error {
	res, err := s.db.Exec(`UPDATE readings SET finished = ? WHERE id = ? AND finished IS NULL`, finished, id)
	if err != nil {
		return err
	}
	if n, _ := res.RowsAffected(); n == 0 {
		return domain.ErrConflict
	}
	return nil
}

// CreateNote は、読んだ記録に学んだことを付けて、id を付けて返す。読んだ記録が無ければ ErrNotFound。
func (s *Store) CreateNote(n domain.Note) (domain.Note, error) {
	if _, err := s.GetReading(n.ReadingID); err != nil {
		return domain.Note{}, err
	}
	res, err := s.db.Exec(`INSERT INTO notes(reading_id, text) VALUES (?, ?)`, n.ReadingID, n.Text)
	if err != nil {
		return domain.Note{}, err
	}
	n.ID, err = res.LastInsertId()
	return n, err
}

// YearlyStats は、年ごとの集計を求める（POL-0001）。
// 読み終えた本の数と読み終えた回数は読み終えた日の年で、使った金額は買った日の年で数える。
// 読み終えていない記録は数えない。本の種類は本の id 単位。
func (s *Store) YearlyStats(year int) (domain.YearlyStats, error) {
	prefix := strconv.Itoa(year) + "-%"
	st := domain.YearlyStats{Year: year}
	err := s.db.QueryRow(`SELECT COUNT(DISTINCT book_id), COUNT(*) FROM readings WHERE finished LIKE ?`, prefix).
		Scan(&st.BooksFinished, &st.ReadingsFinished)
	if err != nil {
		return domain.YearlyStats{}, err
	}
	err = s.db.QueryRow(`SELECT COALESCE(SUM(price), 0) FROM purchases WHERE date LIKE ?`, prefix).Scan(&st.Spent)
	return st, err
}
