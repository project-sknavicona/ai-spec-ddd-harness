//! API の入口。HTTP のサーバーは、受けた要求を `Handler::handle` に渡して応答を返す。

use crate::domain::{self, Book, Note, Purchase, Reading};
use crate::infrastructure::Repository;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

pub struct Handler {
    repo: Mutex<Repository>,
}

type Response = (u16, String);

fn json_response(status: u16, v: Value) -> Response {
    (status, v.to_string())
}

fn error(status: u16, message: &str) -> Response {
    json_response(status, json!({ "error": message }))
}

fn book_json(b: &Book) -> Value {
    json!({ "id": b.id, "title": b.title, "author": b.author, "isbn": b.isbn })
}

fn purchase_json(p: &Purchase) -> Value {
    json!({ "id": p.id, "book_id": p.book_id, "date": p.date, "place": p.place, "price": p.price })
}

fn note_json(n: &Note) -> Value {
    json!({ "id": n.id, "reading_id": n.reading_id, "text": n.text })
}

/// 読んだ記録の応答（学んだことは詳細だけに付ける）。
fn reading_plain_json(r: &Reading) -> Value {
    json!({ "id": r.id, "book_id": r.book_id, "started": r.started, "finished": r.finished })
}

fn reading_json(r: &Reading) -> Value {
    json!({
        "id": r.id, "book_id": r.book_id, "started": r.started, "finished": r.finished,
        "notes": r.notes.iter().map(note_json).collect::<Vec<_>>(),
    })
}

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        Ok(Handler { repo: Mutex::new(Repository::open(db_path)?) })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。本文が無いときは空の文字列。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let repo = match self.repo.lock() {
            Ok(r) => r,
            Err(_) => return error(500, "内部の誤り"),
        };
        match self.route(&repo, method, path, body) {
            Ok(r) => r,
            Err(_) => error(500, "内部の誤りです"),
        }
    }

    fn route(&self, repo: &Repository, method: &str, path: &str, body: &str) -> Result<Response, String> {
        let route_path = path.split('?').next().unwrap_or("");
        let segments: Vec<&str> = route_path.trim_matches('/').split('/').collect();
        match (method, segments.as_slice()) {
            ("POST", ["api", "books"]) => register_book(repo, body),
            ("GET", ["api", "stats", "yearly"]) => yearly_stats(repo, path.split_once('?').map(|x| x.1).unwrap_or("")),
            ("GET", ["api", "books"]) => {
                let books = repo.list_books()?;
                Ok(json_response(200, Value::Array(books.iter().map(book_json).collect())))
            }
            ("GET", ["api", "books", id]) => match parse_id(id) {
                Some(id) => book_detail(repo, id),
                None => Ok(error(404, "本がありません")),
            },
            ("POST", ["api", "books", id, "purchases"]) => match parse_id(id) {
                Some(id) => record_purchase(repo, id, body),
                None => Ok(error(404, "本がありません")),
            },
            ("POST", ["api", "books", id, "readings"]) => match parse_id(id) {
                Some(id) => record_reading(repo, id, body),
                None => Ok(error(404, "本がありません")),
            },
            ("PATCH", ["api", "readings", id]) => match parse_id(id) {
                Some(id) => finish_reading(repo, id, body),
                None => Ok(error(404, "読んだ記録がありません")),
            },
            ("POST", ["api", "readings", id, "notes"]) => match parse_id(id) {
                Some(id) => record_note(repo, id, body),
                None => Ok(error(404, "読んだ記録がありません")),
            },
            ("DELETE", ["api", "books", id]) => match parse_id(id) {
                Some(id) => delete_book(repo, id),
                None => Ok(error(404, "本がありません")),
            },
            _ => Ok(error(404, "見つかりません")),
        }
    }
}

/// id は数字だけ（先頭の 0 や符号は 404）。
fn parse_id(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0')) {
        return None;
    }
    s.parse::<i64>().ok()
}

fn register_book(repo: &Repository, body: &str) -> Result<Response, String> {
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(error(400, "本文が JSON ではありません")),
    };
    let obj = match v.as_object() {
        Some(o) => o,
        None => return Ok(error(400, "本文が JSON のオブジェクトではありません")),
    };
    let title = match obj.get("title").and_then(|t| t.as_str()) {
        Some(t) => t,
        None => return Ok(error(400, "題名がありません")),
    };
    let author = match obj.get("author").and_then(|a| a.as_str()) {
        Some(a) => a,
        None => return Ok(error(400, "著者がありません")),
    };
    let isbn = match obj.get("isbn") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => return Ok(error(400, "ISBN は文字列です")),
    };
    match domain::new_book(title, author, isbn) {
        Ok(nb) => {
            let book = repo.insert_book(&nb)?;
            Ok(json_response(201, book_json(&book)))
        }
        Err(m) => Ok(error(400, &m)),
    }
}

fn book_detail(repo: &Repository, id: i64) -> Result<Response, String> {
    let book = match repo.find_book(id)? {
        Some(b) => b,
        None => return Ok(error(404, "本がありません")),
    };
    let mut v = book_json(&book);
    let purchases = repo.purchases_of(id)?;
    let readings = repo.readings_of(id)?;
    v["purchases"] = Value::Array(purchases.iter().map(purchase_json).collect());
    v["readings"] = Value::Array(readings.iter().map(reading_json).collect());
    Ok(json_response(200, v))
}

fn delete_book(repo: &Repository, id: i64) -> Result<Response, String> {
    if repo.find_book(id)?.is_none() {
        return Ok(error(404, "本がありません"));
    }
    let purchases = repo.purchases_of(id)?.len();
    let readings = repo.readings_of(id)?.len();
    if !domain::can_delete_book(purchases, readings) {
        return Ok(error(409, "買った記録か読んだ記録がある本は削除できません"));
    }
    repo.delete_book(id)?;
    Ok((204, String::new()))
}

/// 本が無い（404）を先に確かめ、そのあとで本文を検査する（400）。
fn record_purchase(repo: &Repository, book_id: i64, body: &str) -> Result<Response, String> {
    if repo.find_book(book_id)?.is_none() {
        return Ok(error(404, "本がありません"));
    }
    let v: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(error(400, "本文が JSON ではありません")),
    };
    let obj = match v.as_object() {
        Some(o) => o,
        None => return Ok(error(400, "本文が JSON のオブジェクトではありません")),
    };
    let date = match obj.get("date").and_then(|d| d.as_str()) {
        Some(d) => d,
        None => return Ok(error(400, "日付がありません")),
    };
    let place = match obj.get("place").and_then(|p| p.as_str()) {
        Some(p) => p,
        None => return Ok(error(400, "場所がありません")),
    };
    let price = match obj.get("price").and_then(|p| p.as_i64()) {
        Some(p) => p,
        None => return Ok(error(400, "値段は整数（円）です")),
    };
    match domain::new_purchase(date, place, price) {
        Ok(np) => {
            let p = repo.insert_purchase(book_id, &np)?;
            Ok(json_response(201, purchase_json(&p)))
        }
        Err(m) => Ok(error(400, &m)),
    }
}

/// 本文が JSON のオブジェクトであることを確かめる。
fn parse_object(body: &str) -> Result<serde_json::Map<String, Value>, Response> {
    match serde_json::from_str::<Value>(body) {
        Ok(Value::Object(o)) => Ok(o),
        Ok(_) => Err(error(400, "本文が JSON のオブジェクトではありません")),
        Err(_) => Err(error(400, "本文が JSON ではありません")),
    }
}

/// 省略か null なら Ok(None)、文字列なら Ok(Some)、それ以外は 400。
fn optional_text<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Result<Option<&'a str>, Response> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(error(400, &format!("{key} は文字列です"))),
    }
}

fn record_reading(repo: &Repository, book_id: i64, body: &str) -> Result<Response, String> {
    if repo.find_book(book_id)?.is_none() {
        return Ok(error(404, "本がありません"));
    }
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let started = match optional_text(&obj, "started") {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(error(400, "読み始めた日がありません")),
        Err(r) => return Ok(r),
    };
    let finished = match optional_text(&obj, "finished") {
        Ok(f) => f,
        Err(r) => return Ok(r),
    };
    match domain::new_reading(started, finished) {
        Ok(nr) => {
            let r = repo.insert_reading(book_id, &nr)?;
            Ok(json_response(201, reading_plain_json(&r)))
        }
        Err(m) => Ok(error(400, &m)),
    }
}

/// 確かめる順：記録が無い（404）、日付の形（400）、すでに読み終えている（409）、読み始めた日より前（400）。
fn finish_reading(repo: &Repository, id: i64, body: &str) -> Result<Response, String> {
    let reading = match repo.find_reading(id)? {
        Some(r) => r,
        None => return Ok(error(404, "読んだ記録がありません")),
    };
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let finished = match optional_text(&obj, "finished") {
        Ok(Some(f)) => f,
        Ok(None) => return Ok(error(400, "読み終えた日がありません")),
        Err(r) => return Ok(r),
    };
    let day = match domain::Day::parse(finished) {
        Ok(d) => d,
        Err(m) => return Ok(error(400, &m)),
    };
    match domain::finish_reading(&reading.started, reading.finished.as_deref(), &day) {
        Ok(()) => {
            repo.set_finished(id, day.as_str())?;
            let updated = repo.find_reading(id)?.ok_or("読んだ記録が消えました")?;
            Ok(json_response(200, reading_plain_json(&updated)))
        }
        Err(domain::FinishError::AlreadyFinished) => Ok(error(409, "すでに読み終えた日があります")),
        Err(domain::FinishError::BeforeStarted) => Ok(error(400, "読み終えた日が読み始めた日より前です")),
    }
}

fn record_note(repo: &Repository, reading_id: i64, body: &str) -> Result<Response, String> {
    if repo.find_reading(reading_id)?.is_none() {
        return Ok(error(404, "読んだ記録がありません"));
    }
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let text = match obj.get("text").and_then(|t| t.as_str()) {
        Some(t) => t,
        None => return Ok(error(400, "学んだことの文章がありません")),
    };
    match domain::new_note(text) {
        Ok(t) => {
            let n = repo.insert_note(reading_id, &t)?;
            Ok(json_response(201, note_json(&n)))
        }
        Err(m) => Ok(error(400, &m)),
    }
}

/// 問い合わせの year（数字ちょうど 4 桁）を取り、その年の集計を返す。
fn yearly_stats(repo: &Repository, query: &str) -> Result<Response, String> {
    let raw = query.split('&').find_map(|kv| kv.strip_prefix("year="));
    let year = match raw.map(domain::Year::parse) {
        Some(Ok(y)) => y,
        Some(Err(m)) => return Ok(error(400, &m)),
        None => return Ok(error(400, "年（year）がありません")),
    };
    let s = repo.yearly_stats(year)?;
    Ok(json_response(
        200,
        json!({
            "year": s.year.number(),
            "books_finished": s.books_finished,
            "readings_finished": s.readings_finished,
            "spent": s.spent,
        }),
    ))
}
