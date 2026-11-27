package infrastructure

import (
	"context"
	"database/sql"
	"errors"
	"strings"

	_ "modernc.org/sqlite"

	"example.com/readinglog/internal/readinglog/domain"
)

const schema = `
CREATE TABLE IF NOT EXISTS books (
	id     INTEGER PRIMARY KEY AUTOINCREMENT,
	title  TEXT NOT NULL,
	author TEXT NOT NULL,
	isbn   TEXT NOT NULL DEFAULT ''
);
CREATE UNIQUE INDEX IF NOT EXISTS books_isbn ON books(isbn) WHERE isbn <> '';
CREATE TABLE IF NOT EXISTS purchases (
	id      INTEGER PRIMARY KEY AUTOINCREMENT,
	book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE RESTRICT,
	date    TEXT NOT NULL,
	place   TEXT NOT NULL,
	price   INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS readings (
	id       INTEGER PRIMARY KEY AUTOINCREMENT,
	book_id  INTEGER NOT NULL REFERENCES books(id) ON DELETE RESTRICT,
	started  TEXT NOT NULL,
	finished TEXT
);
CREATE TABLE IF NOT EXISTS notes (
	id         INTEGER PRIMARY KEY AUTOINCREMENT,
	reading_id INTEGER NOT NULL REFERENCES readings(id) ON DELETE RESTRICT,
	text       TEXT NOT NULL
);
`

// OpenDB は、SQLite のファイルを開き、表が無ければ作る。
func OpenDB(path string) (*sql.DB, error) {
	db, err := sql.Open("sqlite", "file:"+path+"?_pragma=foreign_keys(1)&_pragma=busy_timeout(5000)")
	if err != nil {
		return nil, err
	}
	// 利用者は 1 人。書き込みの競合を避けるため、接続は 1 本にする。
	db.SetMaxOpenConns(1)
	if _, err := db.Exec(schema); err != nil {
		db.Close()
		return nil, err
	}
	return db, nil
}

// SQLiteBooks は、application.BookRepository の SQLite による実装。
type SQLiteBooks struct {
	db *sql.DB
}

func NewSQLiteBooks(db *sql.DB) *SQLiteBooks { return &SQLiteBooks{db: db} }

func (r *SQLiteBooks) Create(ctx context.Context, b domain.Book) (domain.Book, error) {
	res, err := r.db.ExecContext(ctx, `INSERT INTO books(title, author, isbn) VALUES(?, ?, ?)`, b.Title, b.Author, string(b.ISBN))
	if err != nil {
		if strings.Contains(err.Error(), "UNIQUE") {
			return domain.Book{}, domain.ErrISBNDuplicate
		}
		return domain.Book{}, err
	}
	id, err := res.LastInsertId()
	if err != nil {
		return domain.Book{}, err
	}
	b.ID = id
	return b, nil
}

func (r *SQLiteBooks) List(ctx context.Context) ([]domain.Book, error) {
	rows, err := r.db.QueryContext(ctx, `SELECT id, title, author, isbn FROM books ORDER BY id`)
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

func (r *SQLiteBooks) FindByISBN(ctx context.Context, isbn domain.Isbn) (domain.Book, bool, error) {
	var b domain.Book
	err := r.db.QueryRowContext(ctx, `SELECT id, title, author, isbn FROM books WHERE isbn = ?`, string(isbn)).
		Scan(&b.ID, &b.Title, &b.Author, &b.ISBN)
	if errors.Is(err, sql.ErrNoRows) {
		return domain.Book{}, false, nil
	}
	return b, err == nil, err
}

func (r *SQLiteBooks) HasRecords(ctx context.Context, bookID int64) (bool, error) {
	var n int
	err := r.db.QueryRowContext(ctx, `
		SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?) + (SELECT COUNT(*) FROM readings WHERE book_id = ?)`,
		bookID, bookID).Scan(&n)
	return n > 0, err
}

func (r *SQLiteBooks) Delete(ctx context.Context, id int64) error {
	res, err := r.db.ExecContext(ctx, `DELETE FROM books WHERE id = ?`, id)
	if err != nil {
		if strings.Contains(err.Error(), "FOREIGN KEY") {
			return domain.ErrConflict
		}
		return err
	}
	if n, _ := res.RowsAffected(); n == 0 {
		return domain.ErrNotFound
	}
	return nil
}

// Detail は、本に買った記録（買った日の古い順、同じ日は送った順）と、
// 読んだ記録（読み始めた日の古い順、同じ日は送った順）・学んだこと（足した順）を足して返す。
func (r *SQLiteBooks) Detail(ctx context.Context, id int64) (domain.BookDetail, error) {
	d := domain.BookDetail{Purchases: []domain.Purchase{}, Readings: []domain.Reading{}}
	err := r.db.QueryRowContext(ctx, `SELECT id, title, author, isbn FROM books WHERE id = ?`, id).
		Scan(&d.ID, &d.Title, &d.Author, &d.ISBN)
	if errors.Is(err, sql.ErrNoRows) {
		return domain.BookDetail{}, domain.ErrNotFound
	}
	if err != nil {
		return domain.BookDetail{}, err
	}

	prows, err := r.db.QueryContext(ctx,
		`SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ? ORDER BY date, id`, id)
	if err != nil {
		return domain.BookDetail{}, err
	}
	defer prows.Close()
	for prows.Next() {
		var p domain.Purchase
		if err := prows.Scan(&p.ID, &p.BookID, &p.Date, &p.Place, &p.Price); err != nil {
			return domain.BookDetail{}, err
		}
		d.Purchases = append(d.Purchases, p)
	}
	if err := prows.Err(); err != nil {
		return domain.BookDetail{}, err
	}

	rrows, err := r.db.QueryContext(ctx,
		`SELECT id, book_id, started, finished FROM readings WHERE book_id = ? ORDER BY started, id`, id)
	if err != nil {
		return domain.BookDetail{}, err
	}
	defer rrows.Close()
	for rrows.Next() {
		var rd domain.Reading
		var fin sql.NullString
		if err := rrows.Scan(&rd.ID, &rd.BookID, &rd.Started, &fin); err != nil {
			return domain.BookDetail{}, err
		}
		if fin.Valid {
			f := domain.CalendarDate(fin.String)
			rd.Finished = &f
		}
		rd.Notes = []domain.Note{}
		d.Readings = append(d.Readings, rd)
	}
	if err := rrows.Err(); err != nil {
		return domain.BookDetail{}, err
	}

	for i := range d.Readings {
		nrows, err := r.db.QueryContext(ctx,
			`SELECT id, reading_id, text FROM notes WHERE reading_id = ? ORDER BY id`, d.Readings[i].ID)
		if err != nil {
			return domain.BookDetail{}, err
		}
		for nrows.Next() {
			var n domain.Note
			if err := nrows.Scan(&n.ID, &n.ReadingID, &n.Text); err != nil {
				nrows.Close()
				return domain.BookDetail{}, err
			}
			d.Readings[i].Notes = append(d.Readings[i].Notes, n)
		}
		nrows.Close()
	}
	return d, nil
}

// SQLitePurchases は、application.PurchaseRepository の SQLite による実装。
type SQLitePurchases struct {
	db *sql.DB
}

func NewSQLitePurchases(db *sql.DB) *SQLitePurchases { return &SQLitePurchases{db: db} }

func (r *SQLitePurchases) BookExists(ctx context.Context, bookID int64) (bool, error) {
	var n int
	err := r.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM books WHERE id = ?`, bookID).Scan(&n)
	return n > 0, err
}

func (r *SQLitePurchases) Add(ctx context.Context, p domain.Purchase) (domain.Purchase, error) {
	res, err := r.db.ExecContext(ctx,
		`INSERT INTO purchases(book_id, date, place, price) VALUES(?, ?, ?, ?)`,
		p.BookID, string(p.Date), p.Place, int64(p.Price))
	if err != nil {
		if strings.Contains(err.Error(), "FOREIGN KEY") {
			return domain.Purchase{}, domain.ErrNotFound
		}
		return domain.Purchase{}, err
	}
	id, err := res.LastInsertId()
	if err != nil {
		return domain.Purchase{}, err
	}
	p.ID = id
	return p, nil
}

// SQLiteReadings は、application.ReadingRepository の SQLite による実装。
type SQLiteReadings struct {
	db *sql.DB
}

func NewSQLiteReadings(db *sql.DB) *SQLiteReadings { return &SQLiteReadings{db: db} }

func (r *SQLiteReadings) BookExists(ctx context.Context, bookID int64) (bool, error) {
	var n int
	err := r.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM books WHERE id = ?`, bookID).Scan(&n)
	return n > 0, err
}

func (r *SQLiteReadings) AddReading(ctx context.Context, rd domain.Reading) (domain.Reading, error) {
	var fin any
	if rd.Finished != nil {
		fin = string(*rd.Finished)
	}
	res, err := r.db.ExecContext(ctx,
		`INSERT INTO readings(book_id, started, finished) VALUES(?, ?, ?)`, rd.BookID, string(rd.Started), fin)
	if err != nil {
		if strings.Contains(err.Error(), "FOREIGN KEY") {
			return domain.Reading{}, domain.ErrNotFound
		}
		return domain.Reading{}, err
	}
	id, err := res.LastInsertId()
	if err != nil {
		return domain.Reading{}, err
	}
	rd.ID = id
	return rd, nil
}

func (r *SQLiteReadings) GetReading(ctx context.Context, id int64) (domain.Reading, error) {
	var rd domain.Reading
	var fin sql.NullString
	err := r.db.QueryRowContext(ctx, `SELECT id, book_id, started, finished FROM readings WHERE id = ?`, id).
		Scan(&rd.ID, &rd.BookID, &rd.Started, &fin)
	if errors.Is(err, sql.ErrNoRows) {
		return domain.Reading{}, domain.ErrNotFound
	}
	if err != nil {
		return domain.Reading{}, err
	}
	if fin.Valid {
		f := domain.CalendarDate(fin.String)
		rd.Finished = &f
	}
	return rd, nil
}

func (r *SQLiteReadings) SaveFinished(ctx context.Context, id int64, finished domain.CalendarDate) error {
	// finished IS NULL の記録だけを更新する。入れ直しは、ここでも ErrConflict になる
	res, err := r.db.ExecContext(ctx, `UPDATE readings SET finished = ? WHERE id = ? AND finished IS NULL`, string(finished), id)
	if err != nil {
		return err
	}
	if n, _ := res.RowsAffected(); n == 0 {
		return domain.ErrConflict
	}
	return nil
}

func (r *SQLiteReadings) AddNote(ctx context.Context, n domain.Note) (domain.Note, error) {
	res, err := r.db.ExecContext(ctx, `INSERT INTO notes(reading_id, text) VALUES(?, ?)`, n.ReadingID, n.Text)
	if err != nil {
		if strings.Contains(err.Error(), "FOREIGN KEY") {
			return domain.Note{}, domain.ErrNotFound
		}
		return domain.Note{}, err
	}
	id, err := res.LastInsertId()
	if err != nil {
		return domain.Note{}, err
	}
	n.ID = id
	return n, nil
}

// SQLiteStats は、application.StatsRepository の SQLite による実装。毎回、記録から数える。
type SQLiteStats struct {
	db *sql.DB
}

func NewSQLiteStats(db *sql.DB) *SQLiteStats { return &SQLiteStats{db: db} }

func (r *SQLiteStats) Yearly(ctx context.Context, year domain.Year) (domain.YearlyStats, error) {
	prefix := year.Prefix()
	out := domain.YearlyStats{Year: year}
	// 読書の数と金額を、同じ時点の記録から数えるため、読み取りの 1 つのトランザクションにする
	tx, err := r.db.BeginTx(ctx, &sql.TxOptions{ReadOnly: true})
	if err != nil {
		return domain.YearlyStats{}, err
	}
	defer tx.Rollback()
	// 読み終えた日がある記録（読書中は数えない）を、読み終えた日の年で数える。本は重複を除く
	err = tx.QueryRowContext(ctx, `
		SELECT COUNT(DISTINCT book_id), COUNT(*) FROM readings
		WHERE finished IS NOT NULL AND substr(finished, 1, 4) = ?`, prefix).
		Scan(&out.BooksFinished, &out.ReadingsFinished)
	if err != nil {
		return domain.YearlyStats{}, err
	}
	var spent int64
	err = tx.QueryRowContext(ctx, `
		SELECT COALESCE(SUM(price), 0) FROM purchases WHERE substr(date, 1, 4) = ?`, prefix).Scan(&spent)
	if err != nil {
		return domain.YearlyStats{}, err
	}
	out.Spent = domain.Money(spent)
	return out, nil
}
