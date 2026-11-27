use serde_json::{json, Value};

use crate::domain::book::parse_new_book;
use crate::domain::date::CalendarDate;
use crate::domain::purchase::parse_new_purchase;
use crate::domain::stats::{parse_year, yearly};
use crate::domain::reading::{
    parse_finish, parse_new_reading, parse_note, ALREADY_FINISHED_MESSAGE, IN_PROGRESS_MESSAGE,
};
use crate::domain::isbn::IsbnError;
use crate::infra::store::{DeleteOutcome, InsertError, Store};

pub type Response = (u16, String);

fn error(status: u16, message: &str) -> Response {
    (status, json!({ "error": message }).to_string())
}

fn ok(status: u16, value: Value) -> Response {
    (status, value.to_string())
}

fn internal(e: String) -> Response {
    eprintln!("内部の誤り: {e}");
    error(500, "内部の誤りが起きました")
}

pub fn handle(store: &Store, today: CalendarDate, method: &str, path: &str, body: &str) -> Response {
    let route = path.split('?').next().unwrap_or("");
    let parts: Vec<&str> = route.trim_matches('/').split('/').collect();
    match (method, parts.as_slice()) {
        ("POST", ["api", "books"]) => create_book(store, body),
        ("GET", ["api", "books"]) => match store.list_books() {
            Ok(v) => ok(200, Value::Array(v)),
            Err(e) => internal(e),
        },
        ("GET", ["api", "books", id]) => match id.parse::<i64>() {
            Ok(id) => match store.book_detail(id) {
                Ok(Some(v)) => ok(200, v),
                Ok(None) => not_found(),
                Err(e) => internal(e),
            },
            Err(_) => not_found(),
        },
        ("DELETE", ["api", "books", id]) => match id.parse::<i64>() {
            Ok(id) => match store.delete_book(id) {
                Ok(DeleteOutcome::Deleted) => (204, String::new()),
                Ok(DeleteOutcome::NotFound) => not_found(),
                Ok(DeleteOutcome::HasRecords) => error(409, "記録のある本は消せません"),
                Err(e) => internal(e),
            },
            Err(_) => not_found(),
        },
        ("POST", ["api", "books", id, "purchases"]) => match id.parse::<i64>() {
            Ok(id) => create_purchase(store, today, id, body),
            Err(_) => not_found(),
        },
        ("POST", ["api", "books", id, "readings"]) => match id.parse::<i64>() {
            Ok(id) => create_reading(store, today, id, body),
            Err(_) => not_found(),
        },
        ("GET", ["api", "stats", "yearly"]) => {
            let query = path.split_once('?').map(|(_, q)| q);
            match parse_year(query) {
                Ok(year) => match store.stats_facts() {
                    Ok((purchases, readings)) => {
                        let s = yearly(year, &purchases, &readings);
                        ok(
                            200,
                            json!({"year": s.year, "books_finished": s.books_finished, "readings_finished": s.readings_finished, "spent": s.spent}),
                        )
                    }
                    Err(e) => internal(e),
                },
                Err(message) => error(400, &message),
            }
        }
        ("PATCH", ["api", "readings", id]) => match id.parse::<i64>() {
            Ok(id) => finish_reading(store, today, id, body),
            Err(_) => not_found(),
        },
        ("POST", ["api", "readings", id, "notes"]) => match id.parse::<i64>() {
            Ok(id) => create_note(store, id, body),
            Err(_) => not_found(),
        },
        _ => not_found(),
    }
}

fn parse_body(body: &str) -> Result<Value, Response> {
    serde_json::from_str(body).map_err(|_| error(400, "要求の本文を読み取れません"))
}

// 判定の順：記録の有無（404）、入力の検査（400）、状態（409）
fn create_reading(store: &Store, today: CalendarDate, book_id: i64, body: &str) -> Response {
    match store.book_exists(book_id) {
        Ok(true) => {}
        Ok(false) => return not_found(),
        Err(e) => return internal(e),
    }
    let value = match parse_body(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let reading = match parse_new_reading(&value, today) {
        Ok(r) => r,
        Err(message) => return error(400, &message),
    };
    match store.insert_reading(book_id, &reading) {
        Ok(Some(v)) => ok(201, v),
        Ok(None) => error(409, IN_PROGRESS_MESSAGE),
        Err(e) => internal(e),
    }
}

fn finish_reading(store: &Store, today: CalendarDate, reading_id: i64, body: &str) -> Response {
    let (started, finished) = match store.reading_dates(reading_id) {
        Ok(Some(d)) => d,
        Ok(None) => return not_found(),
        Err(e) => return internal(e),
    };
    let value = match parse_body(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let date = match parse_finish(&value, started, today) {
        Ok(d) => d,
        Err(message) => return error(400, &message),
    };
    if finished.is_some() {
        return error(409, ALREADY_FINISHED_MESSAGE);
    }
    match store.finish_reading(reading_id, date) {
        Ok(Some(v)) => ok(200, v),
        Ok(None) => error(409, ALREADY_FINISHED_MESSAGE),
        Err(e) => internal(e),
    }
}

fn create_note(store: &Store, reading_id: i64, body: &str) -> Response {
    match store.reading_dates(reading_id) {
        Ok(Some(_)) => {}
        Ok(None) => return not_found(),
        Err(e) => return internal(e),
    }
    let value = match parse_body(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let text = match parse_note(&value) {
        Ok(t) => t,
        Err(message) => return error(400, &message),
    };
    match store.insert_note(reading_id, &text) {
        Ok(v) => ok(201, v),
        Err(e) => internal(e),
    }
}

fn create_purchase(store: &Store, today: CalendarDate, book_id: i64, body: &str) -> Response {
    // 判定の順：本の有無（404）、入力の検査（400）
    match store.book_exists(book_id) {
        Ok(true) => {}
        Ok(false) => return not_found(),
        Err(e) => return internal(e),
    }
    let value: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return error(400, "要求の本文を読み取れません"),
    };
    let purchase = match parse_new_purchase(&value, today) {
        Ok(p) => p,
        Err(message) => return error(400, &message),
    };
    match store.insert_purchase(book_id, &purchase) {
        Ok(v) => ok(201, v),
        Err(e) => internal(e),
    }
}

fn not_found() -> Response {
    error(404, "見つかりません")
}

fn create_book(store: &Store, body: &str) -> Response {
    let value: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return error(400, "要求の本文を読み取れません"),
    };
    let field = |name: &str| value.get(name).and_then(|v| v.as_str());
    // ISBN は、null か無ければ「無い」。文字列以外は形式の誤り。
    if matches!(value.get("isbn"), Some(v) if !v.is_null() && !v.is_string()) {
        return error(400, IsbnError::Format.message());
    }
    let book = match parse_new_book(field("title"), field("author"), field("isbn")) {
        Ok(b) => b,
        Err(message) => return error(400, &message),
    };
    match store.insert_book(&book) {
        Ok(v) => ok(201, v),
        Err(InsertError::DuplicateIsbn) => error(409, "同じ ISBN の本はすでに登録されています"),
        Err(InsertError::Other(e)) => internal(e),
    }
}
