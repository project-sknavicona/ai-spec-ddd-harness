//! SQLite による保存。

use crate::domain::{Book, NewBook, NewPurchase, NewReading, Note, Purchase, Reading, Year, YearlyStats};
use rusqlite::{params, Connection};
use std::path::Path;

pub struct Repository {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    isbn TEXT
);
CREATE TABLE IF NOT EXISTS purchases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    book_id INTEGER NOT NULL REFERENCES books(id),
    date TEXT NOT NULL,
    place TEXT NOT NULL,
    price INTEGER NOT NULL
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
);
";

fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

impl Repository {
    pub fn open(path: &Path) -> Result<Repository, String> {
        let conn = Connection::open(path).map_err(err)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;").map_err(err)?;
        conn.execute_batch(SCHEMA).map_err(err)?;
        Ok(Repository { conn })
    }

    pub fn insert_book(&self, b: &NewBook) -> Result<Book, String> {
        self.conn
            .execute(
                "INSERT INTO books (title, author, isbn) VALUES (?1, ?2, ?3)",
                params![b.title, b.author, b.isbn],
            )
            .map_err(err)?;
        Ok(Book {
            id: self.conn.last_insert_rowid(),
            title: b.title.clone(),
            author: b.author.clone(),
            isbn: b.isbn.clone(),
        })
    }

    pub fn list_books(&self) -> Result<Vec<Book>, String> {
        let mut st = self
            .conn
            .prepare("SELECT id, title, author, isbn FROM books ORDER BY id")
            .map_err(err)?;
        let rows = st
            .query_map([], |r| {
                Ok(Book { id: r.get(0)?, title: r.get(1)?, author: r.get(2)?, isbn: r.get(3)? })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    pub fn find_book(&self, id: i64) -> Result<Option<Book>, String> {
        let mut st = self
            .conn
            .prepare("SELECT id, title, author, isbn FROM books WHERE id = ?1")
            .map_err(err)?;
        let mut rows = st
            .query_map([id], |r| {
                Ok(Book { id: r.get(0)?, title: r.get(1)?, author: r.get(2)?, isbn: r.get(3)? })
            })
            .map_err(err)?;
        match rows.next() {
            Some(b) => Ok(Some(b.map_err(err)?)),
            None => Ok(None),
        }
    }

    pub fn insert_purchase(&self, book_id: i64, p: &NewPurchase) -> Result<Purchase, String> {
        self.conn
            .execute(
                "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
                params![book_id, p.date.as_str(), p.place, p.price.yen()],
            )
            .map_err(err)?;
        Ok(Purchase {
            id: self.conn.last_insert_rowid(),
            book_id,
            date: p.date.as_str().to_string(),
            place: p.place.clone(),
            price: p.price.yen(),
        })
    }

    pub fn insert_reading(&self, book_id: i64, r: &NewReading) -> Result<Reading, String> {
        let finished = r.finished.as_ref().map(|d| d.as_str().to_string());
        self.conn
            .execute(
                "INSERT INTO readings (book_id, started, finished) VALUES (?1, ?2, ?3)",
                params![book_id, r.started.as_str(), finished],
            )
            .map_err(err)?;
        Ok(Reading {
            id: self.conn.last_insert_rowid(),
            book_id,
            started: r.started.as_str().to_string(),
            finished,
            notes: vec![],
        })
    }

    pub fn find_reading(&self, id: i64) -> Result<Option<Reading>, String> {
        let mut st = self
            .conn
            .prepare("SELECT id, book_id, started, finished FROM readings WHERE id = ?1")
            .map_err(err)?;
        let mut rows = st
            .query_map([id], |r| {
                Ok(Reading {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    started: r.get(2)?,
                    finished: r.get(3)?,
                    notes: vec![],
                })
            })
            .map_err(err)?;
        match rows.next() {
            Some(r) => Ok(Some(r.map_err(err)?)),
            None => Ok(None),
        }
    }

    pub fn set_finished(&self, id: i64, finished: &str) -> Result<(), String> {
        self.conn
            .execute("UPDATE readings SET finished = ?1 WHERE id = ?2", params![finished, id])
            .map_err(err)?;
        Ok(())
    }

    pub fn insert_note(&self, reading_id: i64, text: &str) -> Result<Note, String> {
        self.conn
            .execute("INSERT INTO notes (reading_id, text) VALUES (?1, ?2)", params![reading_id, text])
            .map_err(err)?;
        Ok(Note { id: self.conn.last_insert_rowid(), reading_id, text: text.to_string() })
    }

    /// 年ごとの集計。読み終えた本の数と記録の数は finished の年、使った金額は買った日の年で数える。
    /// finished が無い記録は数えない（NULL は範囲に入らない）。
    pub fn yearly_stats(&self, year: Year) -> Result<YearlyStats, String> {
        let (first, last) = year.first_and_last_day();
        let (books_finished, readings_finished): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(DISTINCT book_id), COUNT(*) FROM readings
                 WHERE finished >= ?1 AND finished <= ?2",
                params![first, last],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let spent: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(price), 0) FROM purchases WHERE date >= ?1 AND date <= ?2",
                params![first, last],
                |r| r.get(0),
            )
            .map_err(err)?;
        Ok(YearlyStats { year, books_finished, readings_finished, spent })
    }

    pub fn purchases_of(&self, book_id: i64) -> Result<Vec<Purchase>, String> {
        let mut st = self
            .conn
            .prepare(
                "SELECT id, book_id, date, place, price FROM purchases
                 WHERE book_id = ?1 ORDER BY date, id",
            )
            .map_err(err)?;
        let rows = st
            .query_map([book_id], |r| {
                Ok(Purchase {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    date: r.get(2)?,
                    place: r.get(3)?,
                    price: r.get(4)?,
                })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    pub fn readings_of(&self, book_id: i64) -> Result<Vec<Reading>, String> {
        let mut st = self
            .conn
            .prepare(
                "SELECT id, book_id, started, finished FROM readings
                 WHERE book_id = ?1 ORDER BY started, id",
            )
            .map_err(err)?;
        let rows = st
            .query_map([book_id], |r| {
                Ok(Reading {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    started: r.get(2)?,
                    finished: r.get(3)?,
                    notes: vec![],
                })
            })
            .map_err(err)?;
        let mut readings = rows.collect::<Result<Vec<_>, _>>().map_err(err)?;
        for r in readings.iter_mut() {
            r.notes = self.notes_of(r.id)?;
        }
        Ok(readings)
    }

    fn notes_of(&self, reading_id: i64) -> Result<Vec<Note>, String> {
        let mut st = self
            .conn
            .prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")
            .map_err(err)?;
        let rows = st
            .query_map([reading_id], |r| {
                Ok(Note { id: r.get(0)?, reading_id: r.get(1)?, text: r.get(2)? })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    pub fn delete_book(&self, id: i64) -> Result<(), String> {
        self.conn.execute("DELETE FROM books WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }
}
