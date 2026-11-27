//! SQLite の操作。

use rusqlite::{params, Connection};
use std::path::Path;

pub struct Store {
    conn: Connection,
}

/// 保存された本。
#[derive(Debug, Clone)]
pub struct BookRow {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub isbn: Option<String>,
}

/// 保存された買った記録。
#[derive(Debug, Clone)]
pub struct PurchaseRow {
    pub id: i64,
    pub book_id: i64,
    pub date: String,
    pub place: Option<String>,
    pub price: i64,
}

/// 保存された読んだ記録。
#[derive(Debug, Clone)]
pub struct ReadingRow {
    pub id: i64,
    pub book_id: i64,
    pub started: String,
    pub finished: Option<String>,
}

/// 保存された学んだこと。
#[derive(Debug, Clone)]
pub struct NoteRow {
    pub id: i64,
    pub reading_id: i64,
    pub text: String,
}

impl Store {
    /// ファイルを開き、表が無ければ作る。
    pub fn open(path: &Path) -> Result<Store, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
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
               place TEXT,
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
               reading_id INTEGER NOT NULL REFERENCES readings(id) ON DELETE CASCADE,
               text TEXT NOT NULL
             );",
        )
        .map_err(|e| e.to_string())?;
        Ok(Store { conn })
    }

    pub fn insert_book(
        &self,
        title: &str,
        author: &str,
        isbn: Option<&str>,
    ) -> Result<BookRow, String> {
        self.conn
            .execute(
                "INSERT INTO books (title, author, isbn) VALUES (?1, ?2, ?3)",
                params![title, author, isbn],
            )
            .map_err(|e| e.to_string())?;
        Ok(BookRow {
            id: self.conn.last_insert_rowid(),
            title: title.to_string(),
            author: author.to_string(),
            isbn: isbn.map(str::to_string),
        })
    }

    /// 登録した順（id の昇順）。
    pub fn list_books(&self) -> Result<Vec<BookRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, author, isbn FROM books ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], row_to_book)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn find_book(&self, id: i64) -> Result<Option<BookRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, author, isbn FROM books WHERE id = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![id], row_to_book)
            .map_err(|e| e.to_string())?;
        match rows.next() {
            Some(r) => r.map(Some).map_err(|e| e.to_string()),
            None => Ok(None),
        }
    }

    /// 買った記録か読んだ記録が 1 件でもあるか（INV-0006）。
    pub fn book_has_records(&self, id: i64) -> Result<bool, String> {
        let n: i64 = self
            .conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?1)
                      + (SELECT COUNT(*) FROM readings WHERE book_id = ?1)",
                params![id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn insert_purchase(
        &self,
        book_id: i64,
        date: &str,
        place: Option<&str>,
        price: i64,
    ) -> Result<PurchaseRow, String> {
        self.conn
            .execute(
                "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
                params![book_id, date, place, price],
            )
            .map_err(|e| e.to_string())?;
        Ok(PurchaseRow {
            id: self.conn.last_insert_rowid(),
            book_id,
            date: date.to_string(),
            place: place.map(str::to_string),
            price,
        })
    }

    /// 買った日の古い順（同じ日は加えた順）。
    pub fn list_purchases(&self, book_id: i64) -> Result<Vec<PurchaseRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, book_id, date, place, price FROM purchases
                 WHERE book_id = ?1 ORDER BY date, id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![book_id], |r| {
                Ok(PurchaseRow {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    date: r.get(2)?,
                    place: r.get(3)?,
                    price: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// 消したときは true、無かったときは false。
    pub fn delete_purchase(&self, id: i64) -> Result<bool, String> {
        let n = self
            .conn
            .execute("DELETE FROM purchases WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn insert_reading(
        &self,
        book_id: i64,
        started: &str,
        finished: Option<&str>,
    ) -> Result<ReadingRow, String> {
        self.conn
            .execute(
                "INSERT INTO readings (book_id, started, finished) VALUES (?1, ?2, ?3)",
                params![book_id, started, finished],
            )
            .map_err(|e| e.to_string())?;
        Ok(ReadingRow {
            id: self.conn.last_insert_rowid(),
            book_id,
            started: started.to_string(),
            finished: finished.map(str::to_string),
        })
    }

    /// 読み始めた日の古い順（同じ日は加えた順）。
    pub fn list_readings(&self, book_id: i64) -> Result<Vec<ReadingRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, book_id, started, finished FROM readings
                 WHERE book_id = ?1 ORDER BY started, id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![book_id], row_to_reading)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn find_reading(&self, id: i64) -> Result<Option<ReadingRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, book_id, started, finished FROM readings WHERE id = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![id], row_to_reading)
            .map_err(|e| e.to_string())?;
        match rows.next() {
            Some(r) => r.map(Some).map_err(|e| e.to_string()),
            None => Ok(None),
        }
    }

    /// 読み終えていない読んだ記録がその本にあるか（INV-0004）。
    pub fn has_unfinished_reading(&self, book_id: i64) -> Result<bool, String> {
        let n: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM readings WHERE book_id = ?1 AND finished IS NULL",
                params![book_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn set_finished(&self, id: i64, finished: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE readings SET finished = ?2 WHERE id = ?1",
                params![id, finished],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 読んだ記録を消す。学んだことも一緒に消える。消したときは true。
    pub fn delete_reading(&self, id: i64) -> Result<bool, String> {
        let n = self
            .conn
            .execute("DELETE FROM readings WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    pub fn insert_note(&self, reading_id: i64, text: &str) -> Result<NoteRow, String> {
        self.conn
            .execute(
                "INSERT INTO notes (reading_id, text) VALUES (?1, ?2)",
                params![reading_id, text],
            )
            .map_err(|e| e.to_string())?;
        Ok(NoteRow {
            id: self.conn.last_insert_rowid(),
            reading_id,
            text: text.to_string(),
        })
    }

    /// 加えた順。
    pub fn list_notes(&self, reading_id: i64) -> Result<Vec<NoteRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![reading_id], |r| {
                Ok(NoteRow {
                    id: r.get(0)?,
                    reading_id: r.get(1)?,
                    text: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// その年の（読み終えた本の数、読み終えた回数、使ったお金）。
    /// 読み終えた日の年と買った日の年で数える。本の数は重複なし。
    pub fn yearly_stats(&self, year: i32) -> Result<(i64, i64, i64), String> {
        let prefix = format!("{year:04}-%");
        let (books, readings): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(DISTINCT book_id), COUNT(*) FROM readings WHERE finished LIKE ?1",
                params![prefix],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        let spent: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(price), 0) FROM purchases WHERE date LIKE ?1",
                params![prefix],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok((books, readings, spent))
    }

    pub fn delete_book(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM books WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn row_to_book(r: &rusqlite::Row) -> rusqlite::Result<BookRow> {
    Ok(BookRow {
        id: r.get(0)?,
        title: r.get(1)?,
        author: r.get(2)?,
        isbn: r.get(3)?,
    })
}

fn row_to_reading(r: &rusqlite::Row) -> rusqlite::Result<ReadingRow> {
    Ok(ReadingRow {
        id: r.get(0)?,
        book_id: r.get(1)?,
        started: r.get(2)?,
        finished: r.get(3)?,
    })
}
