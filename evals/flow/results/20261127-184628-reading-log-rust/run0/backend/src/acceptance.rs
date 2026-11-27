//! API の入口。HTTP のサーバーは、受けた要求を [`Handler::handle`] に渡して応答を返す。
use crate::domain::{is_valid_date, Book, Isbn, Price};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

pub struct Handler {
    conn: Mutex<Connection>,
}

type Resp = (u16, String);

fn err(status: u16, msg: &str) -> Resp {
    (status, json!({ "error": msg }).to_string())
}

fn ok(status: u16, v: Value) -> Resp {
    (status, v.to_string())
}

const SCHEMA: &str = "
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
    price INTEGER NOT NULL CHECK (price >= 0)
);
CREATE TABLE IF NOT EXISTS readings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    book_id INTEGER NOT NULL REFERENCES books(id),
    started TEXT NOT NULL,
    finished TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS one_open_reading ON readings(book_id) WHERE finished IS NULL;
CREATE TABLE IF NOT EXISTS notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reading_id INTEGER NOT NULL REFERENCES readings(id),
    text TEXT NOT NULL
);
";

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
        Ok(Handler {
            conn: Mutex::new(conn),
        })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。本文が無いときは空の文字列。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return err(500, "内部の誤りです"),
        };
        match self.route(&conn, method, &segs, query, body) {
            Ok(r) => r,
            Err(e) => err(500, &e.to_string()),
        }
    }

    fn route(
        &self,
        conn: &Connection,
        method: &str,
        segs: &[&str],
        query: &str,
        body: &str,
    ) -> rusqlite::Result<Resp> {
        match (method, segs) {
            ("POST", ["api", "books"]) => register_book(conn, body),
            ("GET", ["api", "books"]) => list_books(conn),
            ("GET", ["api", "books", id]) => match parse_id(id) {
                Some(id) => get_book(conn, id),
                None => Ok(err(404, "本がありません")),
            },
            ("DELETE", ["api", "books", id]) => match parse_id(id) {
                Some(id) => delete_book(conn, id),
                None => Ok(err(404, "本がありません")),
            },
            ("POST", ["api", "books", id, "purchases"]) => match parse_id(id) {
                Some(id) => record_purchase(conn, id, body),
                None => Ok(err(404, "本がありません")),
            },
            ("POST", ["api", "books", id, "readings"]) => match parse_id(id) {
                Some(id) => record_reading(conn, id, body),
                None => Ok(err(404, "本がありません")),
            },
            ("PATCH", ["api", "readings", id]) => match parse_id(id) {
                Some(id) => finish_reading(conn, id, body),
                None => Ok(err(404, "読んだ記録がありません")),
            },
            ("POST", ["api", "readings", id, "notes"]) => match parse_id(id) {
                Some(id) => record_note(conn, id, body),
                None => Ok(err(404, "読んだ記録がありません")),
            },
            ("GET", ["api", "stats", "yearly"]) => yearly_stats(conn, query),
            _ => Ok(err(404, "見つかりません")),
        }
    }
}

fn parse_id(s: &str) -> Option<i64> {
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok()
}

// ---- books ------------------------------------------------------------

fn book_json(id: i64, title: String, author: String, isbn: Option<String>) -> Value {
    let book = Book {
        id,
        title,
        author,
        isbn: isbn.map(Isbn::from_stored),
    };
    json!({ "id": book.id, "title": book.title, "author": book.author,
            "isbn": book.isbn.as_ref().map(|i| i.as_str()) })
}

fn nonempty_str(v: &Value, key: &str) -> Option<String> {
    let s = v.get(key)?.as_str()?;
    (!s.trim().is_empty()).then(|| s.to_string())
}

fn register_book(conn: &Connection, body: &str) -> rusqlite::Result<Resp> {
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(err(400, "本文が JSON ではありません")),
    };
    let Some(title) = nonempty_str(&v, "title") else {
        return Ok(err(400, "題名を入れてください"));
    };
    let Some(author) = nonempty_str(&v, "author") else {
        return Ok(err(400, "著者を入れてください"));
    };
    let isbn = match v.get("isbn") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => match Isbn::parse(s) {
            Some(n) => Some(n.as_str().to_string()),
            None => return Ok(err(400, "ISBN が正しくありません")),
        },
        Some(_) => return Ok(err(400, "ISBN が正しくありません")),
    };
    if let Some(i) = &isbn {
        let dup: Option<i64> = conn
            .query_row("SELECT id FROM books WHERE isbn = ?1", params![i], |r| {
                r.get(0)
            })
            .optional()?;
        if dup.is_some() {
            return Ok(err(409, "同じ ISBN の本がすでにあります"));
        }
    }
    if let Err(e) = conn.execute(
        "INSERT INTO books(title, author, isbn) VALUES (?1, ?2, ?3)",
        params![title, author, isbn],
    ) {
        // 一意性の制約に当たったら、重複として断る（DB の制約が最後の守り）
        if let rusqlite::Error::SqliteFailure(f, _) = &e {
            if f.code == rusqlite::ErrorCode::ConstraintViolation {
                return Ok(err(409, "同じ ISBN の本がすでにあります"));
            }
        }
        return Err(e);
    }
    let id = conn.last_insert_rowid();
    Ok(ok(201, book_json(id, title, author, isbn)))
}

fn list_books(conn: &Connection) -> rusqlite::Result<Resp> {
    let mut st = conn.prepare("SELECT id, title, author, isbn FROM books ORDER BY id")?;
    let rows = st.query_map([], |r| {
        Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })?;
    let books: Vec<Value> = rows.collect::<Result<_, _>>()?;
    Ok(ok(200, Value::Array(books)))
}

fn get_book(conn: &Connection, id: i64) -> rusqlite::Result<Resp> {
    let book = conn
        .query_row(
            "SELECT id, title, author, isbn FROM books WHERE id = ?1",
            params![id],
            |r| Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some(mut book) = book else {
        return Ok(err(404, "本がありません"));
    };

    let mut st = conn.prepare(
        "SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ?1 ORDER BY date, id",
    )?;
    let purchases: Vec<Value> = st
        .query_map(params![id], |r| {
            Ok(
                json!({ "id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?,
                       "date": r.get::<_, String>(2)?, "place": r.get::<_, String>(3)?,
                       "price": r.get::<_, i64>(4)? }),
            )
        })?
        .collect::<Result<_, _>>()?;

    let mut st = conn.prepare(
        "SELECT id, book_id, started, finished FROM readings WHERE book_id = ?1 ORDER BY started, id",
    )?;
    let readings_raw: Vec<(i64, i64, String, Option<String>)> = st
        .query_map(params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut readings = Vec::new();
    for (rid, bid, started, finished) in readings_raw {
        let mut st = conn
            .prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")?;
        let notes: Vec<Value> = st
            .query_map(params![rid], |r| {
                Ok(
                    json!({ "id": r.get::<_, i64>(0)?, "reading_id": r.get::<_, i64>(1)?,
                           "text": r.get::<_, String>(2)? }),
                )
            })?
            .collect::<Result<_, _>>()?;
        readings.push(json!({ "id": rid, "book_id": bid, "started": started,
                              "finished": finished, "notes": notes }));
    }
    book["purchases"] = Value::Array(purchases);
    book["readings"] = Value::Array(readings);
    Ok(ok(200, book))
}

fn delete_book(conn: &Connection, id: i64) -> rusqlite::Result<Resp> {
    let exists: Option<i64> = conn
        .query_row("SELECT id FROM books WHERE id = ?1", params![id], |r| {
            r.get(0)
        })
        .optional()?;
    if exists.is_none() {
        return Ok(err(404, "本がありません"));
    }
    let records: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?1) + (SELECT COUNT(*) FROM readings WHERE book_id = ?1)",
        params![id],
        |r| r.get(0),
    )?;
    if records > 0 {
        return Ok(err(409, "記録がある本は消せません"));
    }
    // 記録の有無の確かめと削除を、1 つの文で行う（確かめたあとに記録が足される余地を残さない）
    let n = conn.execute(
        "DELETE FROM books WHERE id = ?1
           AND NOT EXISTS (SELECT 1 FROM purchases WHERE book_id = ?1)
           AND NOT EXISTS (SELECT 1 FROM readings WHERE book_id = ?1)",
        params![id],
    )?;
    if n == 0 {
        return Ok(err(409, "記録がある本は消せません"));
    }
    Ok((204, String::new()))
}

// ---- purchases --------------------------------------------------------

fn record_purchase(conn: &Connection, book_id: i64, body: &str) -> rusqlite::Result<Resp> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM books WHERE id = ?1",
            params![book_id],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Ok(err(404, "本がありません"));
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(err(400, "本文が JSON ではありません")),
    };
    let date = match v.get("date").and_then(Value::as_str) {
        Some(d) if is_valid_date(d) => d.to_string(),
        _ => return Ok(err(400, "買った日が正しくありません")),
    };
    let Some(place) = nonempty_str(&v, "place") else {
        return Ok(err(400, "買った場所を入れてください"));
    };
    let Some(price) = v.get("price").and_then(Value::as_i64).and_then(Price::new) else {
        return Ok(err(400, "価格は 0 以上の整数で入れてください"));
    };
    conn.execute(
        "INSERT INTO purchases(book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
        params![book_id, date, place, price.yen()],
    )?;
    let id = conn.last_insert_rowid();
    Ok(ok(
        201,
        json!({ "id": id, "book_id": book_id, "date": date, "place": place, "price": price.yen() }),
    ))
}

// ---- readings / notes ---------------------------------------------------

fn is_constraint(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation)
}

fn reading_json(id: i64, book_id: i64, started: &str, finished: Option<&str>) -> Value {
    json!({ "id": id, "book_id": book_id, "started": started, "finished": finished })
}

fn record_reading(conn: &Connection, book_id: i64, body: &str) -> rusqlite::Result<Resp> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM books WHERE id = ?1",
            params![book_id],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Ok(err(404, "本がありません"));
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(err(400, "本文が JSON ではありません")),
    };
    let started = match v.get("started").and_then(Value::as_str) {
        Some(d) if is_valid_date(d) => d.to_string(),
        _ => return Ok(err(400, "読み始めた日が正しくありません")),
    };
    let finished = match v.get("finished") {
        None | Some(Value::Null) => None,
        Some(Value::String(d)) if is_valid_date(d) => Some(d.to_string()),
        Some(_) => return Ok(err(400, "読み終えた日が正しくありません")),
    };
    if let Some(f) = &finished {
        if f.as_str() < started.as_str() {
            return Ok(err(400, "読み終えた日は読み始めた日より前にできません"));
        }
    }
    if let Err(e) = conn.execute(
        "INSERT INTO readings(book_id, started, finished) VALUES (?1, ?2, ?3)",
        params![book_id, started, finished],
    ) {
        if is_constraint(&e) {
            return Ok(err(409, "読み終えていない記録がすでにあります"));
        }
        return Err(e);
    }
    let id = conn.last_insert_rowid();
    Ok(ok(
        201,
        reading_json(id, book_id, &started, finished.as_deref()),
    ))
}

fn finish_reading(conn: &Connection, id: i64, body: &str) -> rusqlite::Result<Resp> {
    let row: Option<(i64, String, Option<String>)> = conn
        .query_row(
            "SELECT book_id, started, finished FROM readings WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((book_id, started, current)) = row else {
        return Ok(err(404, "読んだ記録がありません"));
    };
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(err(400, "本文が JSON ではありません")),
    };
    let finished = match v.get("finished").and_then(Value::as_str) {
        Some(d) if is_valid_date(d) => d.to_string(),
        _ => return Ok(err(400, "読み終えた日が正しくありません")),
    };
    if finished.as_str() < started.as_str() {
        return Ok(err(400, "読み終えた日は読み始めた日より前にできません"));
    }
    if current.is_some() {
        return Ok(err(409, "読み終えた日は書き換えられません"));
    }
    let n = conn.execute(
        "UPDATE readings SET finished = ?1 WHERE id = ?2 AND finished IS NULL",
        params![finished, id],
    )?;
    if n == 0 {
        return Ok(err(409, "読み終えた日は書き換えられません"));
    }
    Ok(ok(
        200,
        reading_json(id, book_id, &started, Some(&finished)),
    ))
}

fn record_note(conn: &Connection, reading_id: i64, body: &str) -> rusqlite::Result<Resp> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM readings WHERE id = ?1",
            params![reading_id],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Ok(err(404, "読んだ記録がありません"));
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(err(400, "本文が JSON ではありません")),
    };
    let Some(text) = nonempty_str(&v, "text") else {
        return Ok(err(400, "学んだことを入れてください"));
    };
    conn.execute(
        "INSERT INTO notes(reading_id, text) VALUES (?1, ?2)",
        params![reading_id, text],
    )?;
    let id = conn.last_insert_rowid();
    Ok(ok(
        201,
        json!({ "id": id, "reading_id": reading_id, "text": text }),
    ))
}

// ---- stats --------------------------------------------------------------

/// 問い合わせの year を、4 桁（1000 から 9999）の整数として読む。
fn parse_year(query: &str) -> Option<i64> {
    let raw = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == "year")?
        .1;
    if raw.len() != 4 || !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let y: i64 = raw.parse().ok()?;
    (1000..=9999).contains(&y).then_some(y)
}

fn yearly_stats(conn: &Connection, query: &str) -> rusqlite::Result<Resp> {
    let Some(year) = parse_year(query) else {
        return Ok(err(400, "年は 4 桁の整数で入れてください"));
    };
    let y = format!("{:04}", year);
    let spent: i64 = conn.query_row(
        "SELECT COALESCE(SUM(price), 0) FROM purchases WHERE substr(date, 1, 4) = ?1",
        params![y],
        |r| r.get(0),
    )?;
    let (readings_finished, books_finished): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COUNT(DISTINCT book_id) FROM readings
          WHERE finished IS NOT NULL AND substr(finished, 1, 4) = ?1",
        params![y],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(ok(
        200,
        json!({ "year": year, "books_finished": books_finished,
                "readings_finished": readings_finished, "spent": spent }),
    ))
}
