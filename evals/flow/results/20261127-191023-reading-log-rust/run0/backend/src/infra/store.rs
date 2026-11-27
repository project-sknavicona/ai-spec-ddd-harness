use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::domain::book::NewBook;
use crate::domain::date::CalendarDate;
use crate::domain::purchase::NewPurchase;
use crate::domain::reading::NewReading;
use crate::domain::stats::{PurchaseFact, ReadingFact};

pub struct Store {
    conn: Mutex<Connection>,
}

pub enum InsertError {
    DuplicateIsbn,
    Other(String),
}

pub enum DeleteOutcome {
    Deleted,
    NotFound,
    HasRecords,
}

const SCHEMA: &str = "
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS books (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  author TEXT NOT NULL,
  isbn TEXT UNIQUE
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
CREATE UNIQUE INDEX IF NOT EXISTS one_reading_in_progress_per_book ON readings(book_id) WHERE finished IS NULL;
CREATE TABLE IF NOT EXISTS notes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  reading_id INTEGER NOT NULL REFERENCES readings(id),
  text TEXT NOT NULL
);
";

fn book_json(id: i64, title: String, author: String, isbn: Option<String>) -> Value {
    json!({"id": id, "title": title, "author": author, "isbn": isbn})
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
        Ok(Store { conn: Mutex::new(conn) })
    }

    pub fn insert_book(&self, b: &NewBook) -> Result<Value, InsertError> {
        let conn = self.conn.lock().unwrap();
        let isbn_text: Option<String> = b.isbn.as_ref().map(|i| i.as_str().to_string());
        if let Some(isbn) = &isbn_text {
            let dup: Option<i64> = conn
                .query_row("SELECT id FROM books WHERE isbn = ?1", params![isbn], |r| r.get(0))
                .optional()
                .map_err(|e| InsertError::Other(e.to_string()))?;
            if dup.is_some() {
                return Err(InsertError::DuplicateIsbn);
            }
        }
        match conn.execute(
            "INSERT INTO books (title, author, isbn) VALUES (?1, ?2, ?3)",
            params![b.title, b.author, isbn_text],
        ) {
            Ok(_) => Ok(book_json(conn.last_insert_rowid(), b.title.clone(), b.author.clone(), isbn_text.clone())),
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(InsertError::DuplicateIsbn)
            }
            Err(e) => Err(InsertError::Other(e.to_string())),
        }
    }

    pub fn list_books(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, title, author, isbn FROM books ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// 本に、買った記録と読んだ記録（学んだこと付き）を日付の古い順（同じ日は id の小さい順）で添えて返す。
    pub fn book_detail(&self, id: i64) -> Result<Option<Value>, String> {
        let conn = self.conn.lock().unwrap();
        let book = conn
            .query_row("SELECT id, title, author, isbn FROM books WHERE id = ?1", params![id], |r| {
                Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(mut book) = book else { return Ok(None) };

        let mut stmt = conn
            .prepare("SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ?1 ORDER BY date, id")
            .map_err(|e| e.to_string())?;
        let purchases = stmt
            .query_map(params![id], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "date": r.get::<_, String>(2)?,
                          "place": r.get::<_, Option<String>>(3)?, "price": r.get::<_, i64>(4)?}))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut stmt = conn
            .prepare("SELECT id, book_id, started, finished FROM readings WHERE book_id = ?1 ORDER BY started, id")
            .map_err(|e| e.to_string())?;
        let mut readings = stmt
            .query_map(params![id], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "started": r.get::<_, String>(2)?,
                          "finished": r.get::<_, Option<String>>(3)?}))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        for reading in readings.iter_mut() {
            let rid = reading["id"].as_i64().unwrap();
            let mut stmt = conn
                .prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")
                .map_err(|e| e.to_string())?;
            let notes = stmt
                .query_map(params![rid], |r| {
                    Ok(json!({"id": r.get::<_, i64>(0)?, "reading_id": r.get::<_, i64>(1)?, "text": r.get::<_, String>(2)?}))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            reading["notes"] = Value::Array(notes);
        }
        book["purchases"] = Value::Array(purchases);
        book["readings"] = Value::Array(readings);
        Ok(Some(book))
    }

    pub fn book_exists(&self, id: i64) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        let found: Option<i64> = conn
            .query_row("SELECT id FROM books WHERE id = ?1", params![id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(found.is_some())
    }

    pub fn insert_purchase(&self, book_id: i64, p: &NewPurchase) -> Result<Value, String> {
        let conn = self.conn.lock().unwrap();
        let date = p.date.to_text();
        conn.execute(
            "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
            params![book_id, date, p.place, p.price.yen()],
        )
        .map_err(|e| e.to_string())?;
        Ok(json!({"id": conn.last_insert_rowid(), "book_id": book_id, "date": date, "place": p.place, "price": p.price.yen()}))
    }

    /// 読んだ記録を足す。読み終えた日が空の記録は、読書中の記録が無いときだけ足せる（INV-0007）。
    /// 調べと挿入は 1 つのロックの中で行い、保存の層でも一意の索引で守る。足せなければ None。
    pub fn insert_reading(&self, book_id: i64, r: &NewReading) -> Result<Option<Value>, String> {
        let conn = self.conn.lock().unwrap();
        if r.finished.is_none() {
            let n: i64 = conn
                .query_row("SELECT COUNT(*) FROM readings WHERE book_id = ?1 AND finished IS NULL", params![book_id], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            if n > 0 {
                return Ok(None);
            }
        }
        let started = r.started.to_text();
        let finished = r.finished.map(|d| d.to_text());
        match conn.execute(
            "INSERT INTO readings (book_id, started, finished) VALUES (?1, ?2, ?3)",
            params![book_id, started, finished],
        ) {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => {
                return Ok(None)
            }
            Err(e) => return Err(e.to_string()),
        }
        Ok(Some(json!({"id": conn.last_insert_rowid(), "book_id": book_id, "started": started, "finished": finished})))
    }

    /// 読んだ記録の (読み始めた日, 読み終えた日)。無ければ None。
    pub fn reading_dates(&self, reading_id: i64) -> Result<Option<(CalendarDate, Option<CalendarDate>)>, String> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(String, Option<String>)> = conn
            .query_row("SELECT started, finished FROM readings WHERE id = ?1", params![reading_id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(row.map(|(s, f)| {
            (CalendarDate::parse(&s).expect("保存された日付"), f.and_then(|t| CalendarDate::parse(&t)))
        }))
    }

    /// 読み終えた日が空の記録にだけ、読み終えた日を入れる。入れた記録を返す。
    pub fn finish_reading(&self, reading_id: i64, finished: CalendarDate) -> Result<Option<Value>, String> {
        let conn = self.conn.lock().unwrap();
        let changed = conn
            .execute(
                "UPDATE readings SET finished = ?2 WHERE id = ?1 AND finished IS NULL",
                params![reading_id, finished.to_text()],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Ok(None);
        }
        conn.query_row("SELECT id, book_id, started, finished FROM readings WHERE id = ?1", params![reading_id], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "started": r.get::<_, String>(2)?,
                      "finished": r.get::<_, Option<String>>(3)?}))
        })
        .map(Some)
        .map_err(|e| e.to_string())
    }

    pub fn insert_note(&self, reading_id: i64, text: &str) -> Result<Value, String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("INSERT INTO notes (reading_id, text) VALUES (?1, ?2)", params![reading_id, text])
            .map_err(|e| e.to_string())?;
        Ok(json!({"id": conn.last_insert_rowid(), "reading_id": reading_id, "text": text}))
    }

    /// 集計に要る事実（買った記録の日付と価格、読んだ記録の本と読み終えた日）を、すべて返す。
    pub fn stats_facts(&self) -> Result<(Vec<PurchaseFact>, Vec<ReadingFact>), String> {
        let conn = self.conn.lock().unwrap();
        let parse = |t: String| CalendarDate::parse(&t).ok_or_else(|| format!("保存された日付が正しくありません：{t}"));
        let mut stmt = conn.prepare("SELECT date, price FROM purchases").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut purchases = Vec::new();
        for (date, price) in rows {
            purchases.push(PurchaseFact { date: parse(date)?, price });
        }
        let mut stmt = conn.prepare("SELECT book_id, finished FROM readings").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut readings = Vec::new();
        for (book_id, finished) in rows {
            readings.push(ReadingFact { book_id, finished: finished.map(parse).transpose()? });
        }
        Ok((purchases, readings))
    }

    /// 買った記録も読んだ記録も無い本だけ消す（INV-0003）。
    pub fn delete_book(&self, id: i64) -> Result<DeleteOutcome, String> {
        let conn = self.conn.lock().unwrap();
        let exists: Option<i64> = conn
            .query_row("SELECT id FROM books WHERE id = ?1", params![id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_none() {
            return Ok(DeleteOutcome::NotFound);
        }
        let records: i64 = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?1) + (SELECT COUNT(*) FROM readings WHERE book_id = ?1)",
                params![id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if records > 0 {
            return Ok(DeleteOutcome::HasRecords);
        }
        conn.execute("DELETE FROM books WHERE id = ?1", params![id]).map_err(|e| e.to_string())?;
        Ok(DeleteOutcome::Deleted)
    }
}
