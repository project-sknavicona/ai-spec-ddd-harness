//! API の入口。HTTP のサーバーは、受けた要求をこの入口に渡して応答を返す。
use crate::domain::{Book, Isbn, Money, Note, Purchase, Reading, YearlySummary};
use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

pub struct Handler {
    conn: Mutex<Connection>,
}

type Resp = (u16, String);

fn json_resp(status: u16, v: Value) -> Resp {
    (status, v.to_string())
}

fn err(status: u16, msg: &str) -> Resp {
    json_resp(status, json!({ "error": msg }))
}

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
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
             );",
        )
        .map_err(|e| e.to_string())?;
        Ok(Handler { conn: Mutex::new(conn) })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。本文が無いときは空の文字列。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let route = path.split('?').next().unwrap_or("");
        let parts: Vec<&str> = route.trim_matches('/').split('/').collect();
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return err(500, "内部エラー"),
        };
        match (method, parts.as_slice()) {
            ("POST", ["api", "books"]) => create_book(&conn, body),
            ("GET", ["api", "books"]) => list_books(&conn),
            ("GET", ["api", "books", id]) => match id.parse::<i64>() {
                Ok(id) => get_book(&conn, id),
                Err(_) => err(404, "本が見つかりません"),
            },
            ("DELETE", ["api", "books", id]) => match id.parse::<i64>() {
                Ok(id) => delete_book(&conn, id),
                Err(_) => err(404, "本が見つかりません"),
            },
            ("POST", ["api", "books", id, "purchases"]) => match id.parse::<i64>() {
                Ok(id) => add_purchase(&conn, id, body),
                Err(_) => err(404, "本が見つかりません"),
            },
            ("POST", ["api", "books", id, "readings"]) => match id.parse::<i64>() {
                Ok(id) => add_reading(&conn, id, body),
                Err(_) => err(404, "本が見つかりません"),
            },
            ("POST", ["api", "readings", id, "notes"]) => match id.parse::<i64>() {
                Ok(id) => add_note(&conn, id, body),
                Err(_) => err(404, "読んだ記録が見つかりません"),
            },
            ("GET", ["api", "stats", "yearly"]) => yearly(&conn, path.split_once('?').map(|x| x.1).unwrap_or("")),
            _ => err(404, "見つかりません"),
        }
    }
}

fn yearly(conn: &Connection, query: &str) -> Resp {
    let year_text = query.split('&').find_map(|kv| kv.strip_prefix("year="));
    let year = match year_text.map(YearlySummary::parse_year) {
        Some(Ok(y)) => y,
        Some(Err(m)) => return err(400, &m),
        None => return err(400, "year を指定してください"),
    };
    let prefix = format!("{year:04}");
    let result: rusqlite::Result<YearlySummary> = (|| {
        let spent: i64 = conn.query_row(
            "SELECT COALESCE(SUM(price), 0) FROM purchases WHERE substr(date, 1, 4) = ?1",
            [&prefix],
            |r| r.get(0),
        )?;
        let (readings, books): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COUNT(DISTINCT book_id) FROM readings WHERE finished IS NOT NULL AND substr(finished, 1, 4) = ?1",
            [&prefix],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(YearlySummary {
            year,
            books_finished: books,
            readings_finished: readings,
            spent: Money::yen(spent).map_err(|_| rusqlite::Error::InvalidQuery)?,
        })
    })();
    match result {
        Ok(s) => json_resp(200, s.to_json()),
        Err(_) => err(500, "内部エラー"),
    }
}

fn add_reading(conn: &Connection, book_id: i64, body: &str) -> Resp {
    match book_exists(conn, book_id) {
        Ok(true) => {}
        Ok(false) => return err(404, "本が見つかりません"),
        Err(_) => return err(500, "内部エラー"),
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return err(400, "本文が JSON ではありません"),
    };
    let Some(started) = v.get("started").and_then(Value::as_str) else {
        return err(400, "読み始めた日は必須です");
    };
    let finished = match v.get("finished") {
        None | Some(Value::Null) => None,
        Some(Value::String(f)) => Some(f.as_str()),
        Some(_) => return err(400, "読み終えた日は日付の文字列でなければなりません"),
    };
    let mut r = match Reading::new(book_id, started, finished) {
        Ok(r) => r,
        Err(m) => return err(400, &m),
    };
    match conn.execute(
        "INSERT INTO readings (book_id, started, finished) VALUES (?1, ?2, ?3)",
        params![r.book_id, r.started, r.finished],
    ) {
        Ok(_) => {
            r.id = conn.last_insert_rowid();
            json_resp(201, r.to_json())
        }
        Err(_) => err(500, "内部エラー"),
    }
}

fn add_note(conn: &Connection, reading_id: i64, body: &str) -> Resp {
    let exists = conn
        .query_row("SELECT COUNT(*) FROM readings WHERE id = ?1", [reading_id], |r| r.get::<_, i64>(0))
        .map(|n| n > 0);
    match exists {
        Ok(true) => {}
        Ok(false) => return err(404, "読んだ記録が見つかりません"),
        Err(_) => return err(500, "内部エラー"),
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return err(400, "本文が JSON ではありません"),
    };
    let mut n = match Note::new(reading_id, v.get("text").and_then(Value::as_str).unwrap_or("")) {
        Ok(n) => n,
        Err(m) => return err(400, &m),
    };
    match conn.execute("INSERT INTO notes (reading_id, text) VALUES (?1, ?2)", params![n.reading_id, n.text]) {
        Ok(_) => {
            n.id = conn.last_insert_rowid();
            json_resp(201, n.to_json())
        }
        Err(_) => err(500, "内部エラー"),
    }
}

fn book_exists(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.query_row("SELECT COUNT(*) FROM books WHERE id = ?1", [id], |r| r.get::<_, i64>(0))? > 0)
}

fn add_purchase(conn: &Connection, book_id: i64, body: &str) -> Resp {
    match book_exists(conn, book_id) {
        Ok(true) => {}
        Ok(false) => return err(404, "本が見つかりません"),
        Err(_) => return err(500, "内部エラー"),
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return err(400, "本文が JSON ではありません"),
    };
    let (Some(date), Some(place), Some(price)) =
        (v.get("date").and_then(Value::as_str), v.get("place").and_then(Value::as_str), v.get("price").and_then(Value::as_i64))
    else {
        return err(400, "日付・場所・価格（整数）は必須です");
    };
    let mut p = match Purchase::new(book_id, date, place, price) {
        Ok(p) => p,
        Err(m) => return err(400, &m),
    };
    match conn.execute(
        "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
        params![p.book_id, p.date, p.place, p.price.value()],
    ) {
        Ok(_) => {
            p.id = conn.last_insert_rowid();
            json_resp(201, p.to_json())
        }
        Err(_) => err(500, "内部エラー"),
    }
}

fn book_json(id: i64, title: String, author: String, isbn: Option<String>) -> Value {
    Book { id, title, author, isbn: isbn.map(|s| Isbn::parse(&s).expect("保存済みの ISBN")) }.to_json()
}

fn non_blank(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string())
}

fn create_book(conn: &Connection, body: &str) -> Resp {
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return err(400, "本文が JSON ではありません"),
    };
    let isbn = match v.get("isbn") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => match Isbn::parse(s) {
            Ok(n) => Some(n),
            Err(m) => return err(400, &m),
        },
        Some(_) => return err(400, "ISBN は文字列でなければなりません"),
    };
    let mut book = match Book::new(&non_blank(&v, "title").unwrap_or_default(), &non_blank(&v, "author").unwrap_or_default(), isbn) {
        Ok(b) => b,
        Err(m) => return err(400, &m),
    };
    match conn.execute(
        "INSERT INTO books (title, author, isbn) VALUES (?1, ?2, ?3)",
        params![book.title, book.author, book.isbn.as_ref().map(|i| i.as_str())],
    ) {
        Ok(_) => {
            book.id = conn.last_insert_rowid();
            json_resp(201, book.to_json())
        }
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == ErrorCode::ConstraintViolation => {
            err(409, "同じ ISBN の本がすでに登録されています")
        }
        Err(_) => err(500, "内部エラー"),
    }
}

fn list_books(conn: &Connection) -> Resp {
    let result: rusqlite::Result<Vec<Value>> = (|| {
        let mut st = conn.prepare("SELECT id, title, author, isbn FROM books ORDER BY id")?;
        let rows = st.query_map([], |r| Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        rows.collect()
    })();
    match result {
        Ok(v) => json_resp(200, Value::Array(v)),
        Err(_) => err(500, "内部エラー"),
    }
}

fn get_book(conn: &Connection, id: i64) -> Resp {
    let result: rusqlite::Result<Option<Value>> = (|| {
        let book = conn
            .query_row("SELECT id, title, author, isbn FROM books WHERE id = ?1", [id], |r| {
                Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?;
        let Some(mut book) = book else { return Ok(None) };
        let mut st = conn.prepare(
            "SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ?1 ORDER BY date, id",
        )?;
        let purchases: Vec<Value> = st
            .query_map([id], |r| {
                Ok(json!({ "id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "date": r.get::<_, String>(2)?,
                           "place": r.get::<_, String>(3)?, "price": r.get::<_, i64>(4)? }))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut st = conn.prepare(
            "SELECT id, book_id, started, finished FROM readings WHERE book_id = ?1 ORDER BY started, id",
        )?;
        let mut readings: Vec<Value> = st
            .query_map([id], |r| {
                Ok(json!({ "id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "started": r.get::<_, String>(2)?,
                           "finished": r.get::<_, Option<String>>(3)? }))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for reading in readings.iter_mut() {
            let rid = reading["id"].as_i64().unwrap_or(0);
            let mut st = conn.prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")?;
            let notes: Vec<Value> = st
                .query_map([rid], |r| {
                    Ok(json!({ "id": r.get::<_, i64>(0)?, "reading_id": r.get::<_, i64>(1)?, "text": r.get::<_, String>(2)? }))
                })?
                .collect::<rusqlite::Result<_>>()?;
            reading["notes"] = Value::Array(notes);
        }
        book["purchases"] = Value::Array(purchases);
        book["readings"] = Value::Array(readings);
        Ok(Some(book))
    })();
    match result {
        Ok(Some(b)) => json_resp(200, b),
        Ok(None) => err(404, "本が見つかりません"),
        Err(_) => err(500, "内部エラー"),
    }
}

fn delete_book(conn: &Connection, id: i64) -> Resp {
    let result: rusqlite::Result<Resp> = (|| {
        let exists: bool = conn.query_row("SELECT COUNT(*) FROM books WHERE id = ?1", [id], |r| r.get::<_, i64>(0))? > 0;
        if !exists {
            return Ok(err(404, "本が見つかりません"));
        }
        let records: i64 = conn.query_row(
            "SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?1) + (SELECT COUNT(*) FROM readings WHERE book_id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if records > 0 {
            return Ok(err(409, "買った記録か読んだ記録がある本は削除できません"));
        }
        conn.execute("DELETE FROM books WHERE id = ?1", [id])?;
        Ok((204, String::new()))
    })();
    result.unwrap_or_else(|_| err(500, "内部エラー"))
}
