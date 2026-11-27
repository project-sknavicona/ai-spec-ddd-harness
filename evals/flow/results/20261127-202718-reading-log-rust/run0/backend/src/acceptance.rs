//! API の入口。HTTP のサーバーは、受けた要求をこの入口に渡して応答を返す。
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

use crate::domain::{Book, Date, Isbn, Price};

pub struct Handler {
    conn: Mutex<Connection>,
}

type Reply = (u16, String);

fn error(status: u16, message: &str) -> Reply {
    (status, json!({ "error": message }).to_string())
}

fn ok_json(status: u16, value: Value) -> Reply {
    (status, value.to_string())
}

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        let conn = Connection::open(db_path).map_err(|e| format!("データベースを開けません: {e}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS books (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                author TEXT NOT NULL,
                isbn TEXT
            );
            CREATE UNIQUE INDEX IF NOT EXISTS books_isbn ON books(isbn) WHERE isbn IS NOT NULL;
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
        .map_err(|e| format!("表を作れません: {e}"))?;
        Ok(Handler { conn: Mutex::new(conn) })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。本文が無いときは空の文字列。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let route = path.split('?').next().unwrap_or("");
        let segments: Vec<&str> = route.trim_matches('/').split('/').collect();
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return error(500, "サーバーの内部で誤りが起きました"),
        };
        let result = match segments.as_slice() {
            ["api", "books"] => match method {
                "POST" => create_book(&conn, body),
                "GET" => list_books(&conn),
                _ => error(405, "この操作は使えません"),
            },
            ["api", "books", id] => match parse_id(id) {
                None => error(404, "本が見つかりません"),
                Some(id) => match method {
                    "GET" => get_book(&conn, id),
                    "DELETE" => delete_book(&conn, id),
                    _ => error(405, "この操作は使えません"),
                },
            },
            ["api", "books", id, "purchases"] => match (parse_id(id), method) {
                (None, _) => error(404, "本が見つかりません"),
                (Some(id), "POST") => create_purchase(&conn, id, body),
                (Some(_), _) => error(405, "この操作は使えません"),
            },
            ["api", "books", id, "readings"] => match (parse_id(id), method) {
                (None, _) => error(404, "本が見つかりません"),
                (Some(id), "POST") => create_reading(&conn, id, body),
                (Some(_), _) => error(405, "この操作は使えません"),
            },
            ["api", "readings", id, "notes"] => match (parse_id(id), method) {
                (None, _) => error(404, "読んだ記録が見つかりません"),
                (Some(id), "POST") => create_note(&conn, id, body),
                (Some(_), _) => error(405, "この操作は使えません"),
            },
            ["api", "stats", "yearly"] => match method {
                "GET" => yearly_stats(&conn, path.split_once('?').map(|(_, q)| q).unwrap_or("")),
                _ => error(405, "この操作は使えません"),
            },
            _ => error(404, "指定された場所が見つかりません"),
        };
        result
    }
}

fn parse_id(s: &str) -> Option<i64> {
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn internal(e: rusqlite::Error) -> Reply {
    {
        eprintln!("内部の誤り: {e}");
        error(500, "サーバーの内部で誤りが起きました")
    }
}

fn book_json(id: i64, title: String, author: String, isbn: Option<String>) -> Value {
    json!({ "id": id, "title": title, "author": author, "isbn": isbn })
}

fn required_text(obj: &Value, key: &str, label: &str) -> Result<String, Reply> {
    match obj.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        Some(Value::String(_)) | None | Some(Value::Null) => Err(error(400, &format!("{label}を入れてください"))),
        _ => Err(error(400, &format!("{label}は文字で入れてください"))),
    }
}

fn create_book(conn: &Connection, body: &str) -> Reply {
    let obj: Value = match serde_json::from_str(body) {
        Ok(v @ Value::Object(_)) => v,
        _ => return error(400, "要求の本文が正しい JSON ではありません"),
    };
    let title = match required_text(&obj, "title", "題名") {
        Ok(t) => t,
        Err(r) => return r,
    };
    let author = match required_text(&obj, "author", "著者") {
        Ok(t) => t,
        Err(r) => return r,
    };
    let isbn = match obj.get("isbn") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => match Isbn::parse(s) {
            Ok(n) => Some(n),
            Err(m) => return error(400, &m),
        },
        _ => return error(400, "ISBN は文字で入れてください"),
    };
    let book = match Book::new_checked(&title, &author, isbn) {
        Ok(b) => b,
        Err(m) => return error(400, &m),
    };
    let (title, author, isbn) = (book.title, book.author, book.isbn.map(|i| i.as_str().to_string()));
    if let Some(i) = &isbn {
        match conn.query_row("SELECT id FROM books WHERE isbn = ?1", params![i], |r| r.get::<_, i64>(0)).optional() {
            Ok(Some(_)) => return error(409, "同じ ISBN の本が登録済みです"),
            Ok(None) => {}
            Err(e) => return internal(e),
        }
    }
    if let Err(e) = conn.execute(
        "INSERT INTO books (title, author, isbn) VALUES (?1, ?2, ?3)",
        params![title, author, isbn],
    ) {
        return internal(e);
    }
    let id = conn.last_insert_rowid();
    ok_json(201, book_json(id, title, author, isbn))
}

fn list_books(conn: &Connection) -> Reply {
    let mut stmt = match conn.prepare("SELECT id, title, author, isbn FROM books ORDER BY id") {
        Ok(s) => s,
        Err(e) => return internal(e),
    };
    let rows = stmt.query_map([], |r| Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)));
    match rows.and_then(|it| it.collect::<Result<Vec<_>, _>>()) {
        Ok(v) => ok_json(200, Value::Array(v)),
        Err(e) => internal(e),
    }
}

fn find_book(conn: &Connection, id: i64) -> Result<Option<Value>, rusqlite::Error> {
    conn.query_row("SELECT id, title, author, isbn FROM books WHERE id = ?1", params![id], |r| {
        Ok(book_json(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .optional()
}

fn get_book(conn: &Connection, id: i64) -> Reply {
    let mut book = match find_book(conn, id) {
        Ok(Some(b)) => b,
        Ok(None) => return error(404, "本が見つかりません"),
        Err(e) => return internal(e),
    };
    match detail_parts(conn, id) {
        Ok((purchases, readings)) => {
            book["purchases"] = Value::Array(purchases);
            book["readings"] = Value::Array(readings);
            ok_json(200, book)
        }
        Err(e) => internal(e),
    }
}

fn detail_parts(conn: &Connection, book_id: i64) -> Result<(Vec<Value>, Vec<Value>), rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT id, book_id, date, place, price FROM purchases WHERE book_id = ?1 ORDER BY date, id",
    )?;
    let purchases = stmt
        .query_map(params![book_id], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "date": r.get::<_, String>(2)?,
                       "place": r.get::<_, String>(3)?, "price": r.get::<_, i64>(4)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut stmt = conn.prepare(
        "SELECT id, book_id, started, finished FROM readings WHERE book_id = ?1 ORDER BY started, id",
    )?;
    let mut readings = stmt
        .query_map(params![book_id], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "book_id": r.get::<_, i64>(1)?, "started": r.get::<_, String>(2)?,
                       "finished": r.get::<_, Option<String>>(3)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for reading in readings.iter_mut() {
        let rid = reading["id"].as_i64().unwrap_or(0);
        let mut stmt = conn.prepare("SELECT id, reading_id, text FROM notes WHERE reading_id = ?1 ORDER BY id")?;
        let notes = stmt
            .query_map(params![rid], |r| {
                Ok(json!({ "id": r.get::<_, i64>(0)?, "reading_id": r.get::<_, i64>(1)?, "text": r.get::<_, String>(2)? }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        reading["notes"] = Value::Array(notes);
    }
    Ok((purchases, readings))
}

fn delete_book(conn: &Connection, id: i64) -> Reply {
    match find_book(conn, id) {
        Ok(Some(_)) => {}
        Ok(None) => return error(404, "本が見つかりません"),
        Err(e) => return internal(e),
    }
    let count: Result<i64, _> = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM purchases WHERE book_id = ?1) + (SELECT COUNT(*) FROM readings WHERE book_id = ?1)",
        params![id],
        |r| r.get(0),
    );
    match count {
        Ok(0) => {}
        Ok(_) => return error(409, "買った記録か読んだ記録がある本は消せません"),
        Err(e) => return internal(e),
    }
    match conn.execute("DELETE FROM books WHERE id = ?1", params![id]) {
        Ok(_) => (204, String::new()),
        Err(e) => internal(e),
    }
}

/// 本文が JSON の物であることを確かめて返す。
fn json_object(body: &str) -> Result<Value, Reply> {
    match serde_json::from_str(body) {
        Ok(v @ Value::Object(_)) => Ok(v),
        _ => Err(error(400, "要求の本文が正しい JSON ではありません")),
    }
}

fn date_field(obj: &Value, key: &str, label: &str) -> Result<Date, Reply> {
    match obj.get(key) {
        Some(Value::String(s)) => Date::parse(s).map_err(|m| error(400, &format!("{label}：{m}"))),
        None | Some(Value::Null) => Err(error(400, &format!("{label}を入れてください"))),
        _ => Err(error(400, &format!("{label}は文字で入れてください"))),
    }
}

fn create_purchase(conn: &Connection, book_id: i64, body: &str) -> Reply {
    match find_book(conn, book_id) {
        Ok(Some(_)) => {}
        Ok(None) => return error(404, "本が見つかりません"),
        Err(e) => return internal(e),
    }
    let obj = match json_object(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let date = match date_field(&obj, "date", "買った日") {
        Ok(d) => d,
        Err(r) => return r,
    };
    let place = match required_text(&obj, "place", "買った場所") {
        Ok(p) => p,
        Err(r) => return r,
    };
    let price = match obj.get("price") {
        Some(v) if v.is_i64() || v.is_u64() => match v.as_i64().ok_or(()).and_then(|n| Price::new(n).map_err(|_| ())) {
            Ok(p) => p,
            Err(()) => return error(400, "価格は 0 円以上の整数で入れてください"),
        },
        None | Some(Value::Null) => return error(400, "価格を入れてください"),
        _ => return error(400, "価格は 0 円以上の整数で入れてください（小数や文字は使えません）"),
    };
    if let Err(e) = conn.execute(
        "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, ?3, ?4)",
        params![book_id, date.as_str(), place, price.yen()],
    ) {
        return internal(e);
    }
    let id = conn.last_insert_rowid();
    ok_json(
        201,
        json!({ "id": id, "book_id": book_id, "date": date.as_str(), "place": place, "price": price.yen() }),
    )
}

fn create_reading(conn: &Connection, book_id: i64, body: &str) -> Reply {
    match find_book(conn, book_id) {
        Ok(Some(_)) => {}
        Ok(None) => return error(404, "本が見つかりません"),
        Err(e) => return internal(e),
    }
    let obj = match json_object(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let started = match date_field(&obj, "started", "読み始めた日") {
        Ok(d) => d,
        Err(r) => return r,
    };
    let finished = match obj.get("finished") {
        None | Some(Value::Null) => None,
        Some(_) => match date_field(&obj, "finished", "読み終えた日") {
            Ok(d) => Some(d),
            Err(r) => return r,
        },
    };
    if let Some(f) = &finished {
        if f < &started {
            return error(400, "読み終えた日は、読み始めた日と同じ日かそれ以降にしてください");
        }
    }
    let finished_text = finished.as_ref().map(|d| d.as_str().to_string());
    if let Err(e) = conn.execute(
        "INSERT INTO readings (book_id, started, finished) VALUES (?1, ?2, ?3)",
        params![book_id, started.as_str(), finished_text],
    ) {
        return internal(e);
    }
    let id = conn.last_insert_rowid();
    ok_json(
        201,
        json!({ "id": id, "book_id": book_id, "started": started.as_str(), "finished": finished_text }),
    )
}

fn create_note(conn: &Connection, reading_id: i64, body: &str) -> Reply {
    match conn
        .query_row("SELECT id FROM readings WHERE id = ?1", params![reading_id], |r| r.get::<_, i64>(0))
        .optional()
    {
        Ok(Some(_)) => {}
        Ok(None) => return error(404, "読んだ記録が見つかりません"),
        Err(e) => return internal(e),
    }
    let obj = match json_object(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let text = match required_text(&obj, "text", "学んだこと") {
        Ok(t) => t,
        Err(r) => return r,
    };
    if let Err(e) = conn.execute("INSERT INTO notes (reading_id, text) VALUES (?1, ?2)", params![reading_id, text]) {
        return internal(e);
    }
    ok_json(201, json!({ "id": conn.last_insert_rowid(), "reading_id": reading_id, "text": text }))
}

/// 問い合わせの year を、1〜9999 の整数として読む。
fn parse_year(query: &str) -> Result<i64, Reply> {
    let value = query.split('&').find_map(|kv| kv.strip_prefix("year="));
    match value {
        None | Some("") => Err(error(400, "年を入れてください")),
        Some(v) if v.chars().all(|c| c.is_ascii_digit()) => match v.parse::<i64>() {
            Ok(y) if (1..=9999).contains(&y) => Ok(y),
            _ => Err(error(400, "年は 1 から 9999 の整数で入れてください")),
        },
        Some(_) => Err(error(400, "年は 1 から 9999 の整数で入れてください")),
    }
}

fn yearly_stats(conn: &Connection, query: &str) -> Reply {
    let year = match parse_year(query) {
        Ok(y) => y,
        Err(r) => return r,
    };
    // 年は日付の文字列の先頭 4 桁で数える（時刻・タイムゾーンは扱わない）
    let prefix = format!("{year:04}");
    let counts: Result<(i64, i64, i64), _> = conn.query_row(
        "SELECT
           (SELECT COUNT(*) FROM readings WHERE finished IS NOT NULL AND substr(finished, 1, 4) = ?1),
           (SELECT COUNT(DISTINCT book_id) FROM readings WHERE finished IS NOT NULL AND substr(finished, 1, 4) = ?1),
           (SELECT COALESCE(SUM(price), 0) FROM purchases WHERE substr(date, 1, 4) = ?1)",
        params![prefix],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    match counts {
        Ok((readings, books, spent)) => ok_json(
            200,
            json!({ "year": year, "books_finished": books, "readings_finished": readings, "spent": spent }),
        ),
        Err(e) => internal(e),
    }
}
