//! API の入口。HTTP のサーバーは、受けた要求をこの入口に渡して応答を返す。

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

use crate::isbn::Isbn;
use crate::money::Money;

pub struct Handler {
    conn: Mutex<Connection>,
    /// テストで今日を固定するための日付。None なら、この環境のローカルの日付。
    today: Option<String>,
}

type Reply = (u16, String);

fn error(status: u16, message: &str) -> Reply {
    (status, json!({ "error": message }).to_string())
}

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        Handler::open(db_path, None)
    }

    /// 今日の日付（YYYY-MM-DD）を固定した API の入口を返す（テスト用）。
    pub fn with_today(db_path: &Path, today: &str) -> Result<Handler, String> {
        Handler::open(db_path, Some(today.to_string()))
    }

    fn open(db_path: &Path, today: Option<String>) -> Result<Handler, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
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
        Ok(Handler { conn: Mutex::new(conn), today })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let route = path.split('?').next().unwrap_or("");
        let segs: Vec<&str> = route.trim_matches('/').split('/').collect();
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return error(500, "サーバーでエラーが起きました"),
        };
        let today = self
            .today
            .clone()
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
        let result = match (method, segs.as_slice()) {
            ("POST", ["api", "books"]) => create_book(&conn, body),
            ("GET", ["api", "books"]) => list_books(&conn),
            ("GET", ["api", "books", id]) => with_id(id, |id| get_book(&conn, id)),
            ("DELETE", ["api", "books", id]) => with_id(id, |id| delete_book(&conn, id)),
            ("POST", ["api", "books", id, "purchases"]) => with_id(id, |id| create_purchase(&conn, id, body)),
            ("POST", ["api", "books", id, "readings"]) => with_id(id, |id| create_reading(&conn, id, body, &today)),
            ("PATCH", ["api", "readings", id]) => with_id(id, |id| amend_reading(&conn, id, body, &today)),
            ("GET", ["api", "stats", "yearly"]) => yearly_stats(&conn, path),
            ("POST", ["api", "readings", id, "notes"]) => with_id(id, |id| create_note(&conn, id, body)),
            _ => Err(error(404, "見つかりません")),
        };
        match result {
            Ok(r) | Err(r) => r,
        }
    }
}

fn with_id(raw: &str, f: impl FnOnce(i64) -> Result<Reply, Reply>) -> Result<Reply, Reply> {
    match raw.parse::<i64>() {
        Ok(id) => f(id),
        Err(_) => Err(error(404, "見つかりません")),
    }
}

fn db_err(e: rusqlite::Error) -> Reply {
    error(500, &format!("サーバーでエラーが起きました（{}）", e))
}

fn book_json(id: i64, title: String, author: String, isbn: Option<String>) -> Value {
    json!({ "id": id, "title": title, "author": author, "isbn": isbn })
}

fn create_book(conn: &Connection, body: &str) -> Result<Reply, Reply> {
    let v: Value = serde_json::from_str(body).map_err(|_| error(400, "入力の形式が正しくありません"))?;
    let text = |key: &str| -> Option<String> {
        v.get(key).and_then(|x| x.as_str()).map(|s| s.trim().to_string())
    };
    let title = text("title").unwrap_or_default();
    if title.is_empty() {
        return Err(error(400, "題名を入力してください"));
    }
    let author = text("author").unwrap_or_default();
    if author.is_empty() {
        return Err(error(400, "著者を入力してください"));
    }
    let isbn_val = match v.get("isbn") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => Some(Isbn::parse(s).map_err(|m| error(400, &m))?.as_str().to_string()),
        Some(_) => return Err(error(400, "ISBN は 10 桁か 13 桁の数字で入力してください")),
    };
    conn.execute(
        "INSERT INTO books (title, author, isbn) VALUES (?1, ?2, ?3)",
        params![title, author, isbn_val],
    )
    .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    Ok((201, book_json(id, title, author, isbn_val).to_string()))
}

fn list_books(conn: &Connection) -> Result<Reply, Reply> {
    let mut stmt = conn
        .prepare("SELECT id, title, author, isbn FROM books ORDER BY id")
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(db_err)?;
    let mut books = Vec::new();
    for row in rows {
        books.push(row.map_err(db_err)?);
    }
    Ok((200, Value::Array(books).to_string()))
}

fn find_book(conn: &Connection, id: i64) -> Result<Value, Reply> {
    conn.query_row("SELECT id, title, author, isbn FROM books WHERE id = ?1", [id], |r| {
        Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => error(404, "本が見つかりません"),
        e => db_err(e),
    })
}

fn get_book(conn: &Connection, id: i64) -> Result<Reply, Reply> {
    let mut book = find_book(conn, id)?;
    let mut stmt = conn
        .prepare("SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ?1 ORDER BY date, id")
        .map_err(db_err)?;
    let purchases = stmt
        .query_map([id], |r| Ok(purchase_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .map_err(db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_err)?;
    let mut stmt = conn
        .prepare("SELECT id, book_id, started, finished FROM readings WHERE book_id = ?1 ORDER BY started, id")
        .map_err(db_err)?;
    let readings = stmt
        .query_map([id], |r| Ok(reading_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_err)?;
    let mut with_notes = Vec::new();
    for mut reading in readings {
        let rid = reading["id"].as_i64().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")
            .map_err(db_err)?;
        let notes = stmt
            .query_map([rid], |r| Ok(note_json(r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        reading["notes"] = Value::Array(notes);
        with_notes.push(reading);
    }
    book["purchases"] = Value::Array(purchases);
    book["readings"] = Value::Array(with_notes);
    Ok((200, book.to_string()))
}

fn purchase_json(id: i64, book_id: i64, date: String, place: String, price: i64) -> Value {
    json!({ "id": id, "book_id": book_id, "date": date, "place": place, "price": price })
}

fn reading_json(id: i64, book_id: i64, started: String, finished: Option<String>) -> Value {
    json!({ "id": id, "book_id": book_id, "started": started, "finished": finished })
}

fn note_json(id: i64, reading_id: i64, text: String) -> Value {
    json!({ "id": id, "reading_id": reading_id, "text": text })
}

const BAD_DATE: &str = "日付は YYYY-MM-DD の形で入力してください";
const FUTURE_DATE: &str = "日付は今日以前にしてください";
const FINISH_BEFORE_START: &str = "読み終えた日は読み始めた日以降にしてください";

fn parse_body(body: &str) -> Result<Value, Reply> {
    serde_json::from_str(body).map_err(|_| error(400, "入力の形式が正しくありません"))
}

/// 暦に存在する日の「YYYY-MM-DD」だけを受け付ける。
fn valid_date(v: Option<&Value>) -> Result<String, Reply> {
    let s = v.and_then(|x| x.as_str()).ok_or_else(|| error(400, BAD_DATE))?;
    let well_formed = s.len() == 10
        && s.char_indices().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() });
    if !well_formed || chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_err() {
        return Err(error(400, BAD_DATE));
    }
    Ok(s.to_string())
}

fn create_purchase(conn: &Connection, book_id: i64, body: &str) -> Result<Reply, Reply> {
    find_book(conn, book_id)?;
    let v = parse_body(body)?;
    let date = valid_date(v.get("date"))?;
    let place = v.get("place").and_then(|x| x.as_str()).map(|s| s.trim()).unwrap_or("");
    if place.is_empty() {
        return Err(error(400, "場所を入力してください"));
    }
    let price = v
        .get("price")
        .and_then(|x| x.as_i64())
        .ok_or_else(|| error(400, "価格は 0 以上の整数で入力してください"))
        .and_then(|p| Money::new(p).map_err(|m| error(400, &m)))?;
    conn.execute(
        "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
        params![book_id, date, place, price.yen()],
    )
    .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    Ok((201, purchase_json(id, book_id, date, place.to_string(), price.yen()).to_string()))
}

/// 読んだ記録の日付の決まり（INV-0003・INV-0008）。
fn check_reading_dates(started: &str, finished: Option<&str>, today: &str) -> Result<(), Reply> {
    if started > today || finished.map_or(false, |f| f > today) {
        return Err(error(400, FUTURE_DATE));
    }
    if finished.map_or(false, |f| f < started) {
        return Err(error(400, FINISH_BEFORE_START));
    }
    Ok(())
}

fn create_reading(conn: &Connection, book_id: i64, body: &str, today: &str) -> Result<Reply, Reply> {
    find_book(conn, book_id)?;
    let v = parse_body(body)?;
    let started = valid_date(v.get("started"))?;
    let finished = match v.get("finished") {
        None | Some(Value::Null) => None,
        other => Some(valid_date(other)?),
    };
    check_reading_dates(&started, finished.as_deref(), today)?;
    if finished.is_none() {
        let in_progress: i64 = conn
            .query_row("SELECT COUNT(*) FROM readings WHERE book_id = ?1 AND finished IS NULL", [book_id], |r| r.get(0))
            .map_err(db_err)?;
        if in_progress > 0 {
            return Err(error(409, "この本には読書中の記録がすでにあります"));
        }
    }
    conn.execute(
        "INSERT INTO readings (book_id, started, finished) VALUES (?1, ?2, ?3)",
        params![book_id, started, finished],
    )
    .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    Ok((201, reading_json(id, book_id, started, finished).to_string()))
}

fn amend_reading(conn: &Connection, id: i64, body: &str, today: &str) -> Result<Reply, Reply> {
    let (book_id, mut started, mut finished): (i64, String, Option<String>) = conn
        .query_row("SELECT book_id, started, finished FROM readings WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => error(404, "読んだ記録が見つかりません"),
            e => db_err(e),
        })?;
    let v = parse_body(body)?;
    if v.get("started").is_some() {
        started = valid_date(v.get("started"))?;
    }
    match v.get("finished") {
        None => {}
        Some(Value::Null) => return Err(error(400, "読み終えた日を空に戻すことはできません")),
        Some(Value::String(s)) if s.trim().is_empty() => {
            return Err(error(400, "読み終えた日を空に戻すことはできません"))
        }
        other => finished = Some(valid_date(other)?),
    }
    check_reading_dates(&started, finished.as_deref(), today)?;
    conn.execute("UPDATE readings SET started = ?1, finished = ?2 WHERE id = ?3", params![started, finished, id])
        .map_err(db_err)?;
    Ok((200, reading_json(id, book_id, started, finished).to_string()))
}

fn create_note(conn: &Connection, reading_id: i64, body: &str) -> Result<Reply, Reply> {
    conn.query_row("SELECT id FROM readings WHERE id = ?1", [reading_id], |r| r.get::<_, i64>(0))
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => error(404, "読んだ記録が見つかりません"),
            e => db_err(e),
        })?;
    let v = parse_body(body)?;
    let text = v.get("text").and_then(|x| x.as_str()).map(|s| s.trim()).unwrap_or("");
    if text.is_empty() {
        return Err(error(400, "学んだことを入力してください"));
    }
    conn.execute("INSERT INTO notes (reading_id, text) VALUES (?1, ?2)", params![reading_id, text])
        .map_err(db_err)?;
    let id = conn.last_insert_rowid();
    Ok((201, note_json(id, reading_id, text.to_string()).to_string()))
}

fn delete_book(conn: &Connection, id: i64) -> Result<Reply, Reply> {
    find_book(conn, id)?;
    let count = |table: &str| -> Result<i64, Reply> {
        conn.query_row(
            &format!("SELECT COUNT(*) FROM {} WHERE book_id = ?1", table),
            [id],
            |r| r.get(0),
        )
        .map_err(db_err)
    };
    if count("purchases")? + count("readings")? > 0 {
        return Err(error(409, "買った記録か読んだ記録がある本は消せません"));
    }
    conn.execute("DELETE FROM books WHERE id = ?1", [id]).map_err(db_err)?;
    Ok((204, String::new()))
}

const BAD_YEAR: &str = "年は 1 から 9999 の整数で入力してください";

/// year は、半角数字だけの 1〜9999（前後の空白・全角・符号・小数・先頭の 0 は受け付けない）。同じキーが複数あるときは最初の値を使う。
fn parse_year(query: &str) -> Option<u32> {
    let raw = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("year="))?;
    if raw.is_empty() || raw.len() > 4 || raw.starts_with('0') || !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    raw.parse::<u32>().ok().filter(|y| (1..=9999).contains(y))
}

fn yearly_stats(conn: &Connection, path: &str) -> Result<Reply, Reply> {
    let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
    let year = parse_year(query).ok_or_else(|| error(400, BAD_YEAR))?;
    let prefix = format!("{:04}-%", year);
    let (readings_finished, books_finished): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COUNT(DISTINCT book_id) FROM readings WHERE finished LIKE ?1",
            [&prefix],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_err)?;
    let spent: i64 = conn
        .query_row("SELECT COALESCE(SUM(price), 0) FROM purchases WHERE date LIKE ?1", [&prefix], |r| r.get(0))
        .map_err(db_err)?;
    Ok((
        200,
        json!({
            "year": year,
            "books_finished": books_finished,
            "readings_finished": readings_finished,
            "spent": spent,
        })
        .to_string(),
    ))
}
