//! API の入口。HTTP のサーバーは、受けた要求をこの入口に渡して応答を返す。

use crate::book;
use crate::db::{BookRow, NoteRow, PurchaseRow, ReadingRow, Store};
use crate::note;
use crate::purchase;
use crate::reading;
use crate::stats;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

pub struct Handler {
    store: Mutex<Store>,
}

type Response = (u16, String);

fn error(status: u16, message: &str) -> Response {
    (status, json!({ "error": message }).to_string())
}

fn purchase_json(p: &PurchaseRow) -> Value {
    json!({ "id": p.id, "book_id": p.book_id, "date": p.date, "place": p.place, "price": p.price })
}

fn reading_json(r: &ReadingRow) -> Value {
    json!({ "id": r.id, "book_id": r.book_id, "started": r.started, "finished": r.finished })
}

fn note_json(n: &NoteRow) -> Value {
    json!({ "id": n.id, "reading_id": n.reading_id, "text": n.text })
}

fn book_json(b: &BookRow) -> Value {
    json!({ "id": b.id, "title": b.title, "author": b.author, "isbn": b.isbn })
}

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &Path) -> Result<Handler, String> {
        Ok(Handler {
            store: Mutex::new(Store::open(db_path)?),
        })
    }

    /// 1 つの要求を処理する。返すのは (状態コード, 応答の本文の JSON)。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let route = path.split('?').next().unwrap_or("");
        let segments: Vec<&str> = route.split('/').filter(|s| !s.is_empty()).collect();
        let store = match self.store.lock() {
            Ok(s) => s,
            Err(_) => return error(500, "サーバーの内部でエラーが起きました"),
        };
        let result = match (method, segments.as_slice()) {
            ("POST", ["api", "books"]) => create_book(&store, body),
            ("GET", ["api", "books"]) => list_books(&store),
            ("GET", ["api", "stats", "yearly"]) => yearly_stats(&store, path),
            ("GET", ["api", "books", id]) => get_book(&store, id),
            ("DELETE", ["api", "books", id]) => delete_book(&store, id),
            ("POST", ["api", "books", id, "purchases"]) => create_purchase(&store, id, body),
            ("POST", ["api", "books", id, "readings"]) => create_reading(&store, id, body),
            ("PATCH", ["api", "readings", id]) => finish_reading(&store, id, body),
            ("POST", ["api", "readings", id, "notes"]) => create_note(&store, id, body),
            ("DELETE", ["api", "purchases", id]) => delete_purchase(&store, id),
            ("DELETE", ["api", "readings", id]) => delete_reading(&store, id),
            _ => Ok(error(404, "見つかりません")),
        };
        result.unwrap_or_else(|e| {
            eprintln!("内部エラー：{e}");
            error(500, "サーバーの内部でエラーが起きました。しばらくしてから、もう一度お試しください")
        })
    }
}

fn parse_id(s: &str) -> Option<i64> {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn create_book(store: &Store, body: &str) -> Result<Response, String> {
    let value: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Ok(error(400, "入力が正しい形ではありません")),
    };
    let obj = match value.as_object() {
        Some(o) => o,
        None => return Ok(error(400, "入力が正しい形ではありません")),
    };
    let title = match field_text(obj.get("title")) {
        Ok(v) => v,
        Err(()) => return Ok(error(400, "題名は文字で入力してください")),
    };
    let author = match field_text(obj.get("author")) {
        Ok(v) => v,
        Err(()) => return Ok(error(400, "著者は文字で入力してください")),
    };
    let isbn = match field_text(obj.get("isbn")) {
        Ok(v) => v,
        Err(()) => return Ok(error(400, "ISBN は文字で入力してください")),
    };
    let book = match book::validate_new_book(title, author, isbn) {
        Ok(b) => b,
        Err(message) => return Ok(error(400, &message)),
    };
    let row = store.insert_book(&book.title, &book.author, book.isbn.as_ref().map(|i| i.as_str()))?;
    Ok((201, book_json(&row).to_string()))
}

/// 無い・null は None、文字は Some、それ以外（数など）は誤り。
fn field_text(v: Option<&Value>) -> Result<Option<&str>, ()> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(()),
    }
}

fn parse_object(body: &str) -> Result<serde_json::Map<String, Value>, Response> {
    match serde_json::from_str::<Value>(body) {
        Ok(Value::Object(o)) => Ok(o),
        _ => Err(error(400, "入力が正しい形ではありません")),
    }
}

/// 文字の項目を読む。型が違うときは、項目名を入れた誤りの文にする。
fn text_field<'a>(
    obj: &'a serde_json::Map<String, Value>,
    key: &str,
    label: &str,
) -> Result<Option<&'a str>, Response> {
    field_text(obj.get(key)).map_err(|()| error(400, &format!("{label}は文字で入力してください")))
}

fn create_purchase(store: &Store, id: &str, body: &str) -> Result<Response, String> {
    let Some(book_id) = parse_id(id).filter(|id| store.find_book(*id).ok().flatten().is_some()) else {
        return Ok(error(404, "本が見つかりません"));
    };
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let date = match text_field(&obj, "date", "買った日") {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let place = match text_field(&obj, "place", "場所") {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    // 価格は JSON の整数だけ。文字列・小数・null・無いものは、整数として読めない。
    let price = obj.get("price").and_then(|v| if v.is_i64() { v.as_i64() } else { None });
    let p = match purchase::validate_purchase(date, place, price) {
        Ok(p) => p,
        Err(message) => return Ok(error(400, &message)),
    };
    let row = store.insert_purchase(book_id, p.date.as_str(), p.place.as_deref(), p.price.yen())?;
    Ok((201, purchase_json(&row).to_string()))
}

fn create_reading(store: &Store, id: &str, body: &str) -> Result<Response, String> {
    let Some(book_id) = parse_id(id).filter(|id| store.find_book(*id).ok().flatten().is_some()) else {
        return Ok(error(404, "本が見つかりません"));
    };
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let started = match text_field(&obj, "started", "読み始めた日") {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let finished = match text_field(&obj, "finished", "読み終えた日") {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let r = match reading::validate_reading(started, finished) {
        Ok(r) => r,
        Err(message) => return Ok(error(400, &message)),
    };
    if store.has_unfinished_reading(book_id)? {
        return Ok(error(
            409,
            "読み終えていない読んだ記録があるので、新しい記録は加えられません。先に読み終えた日を入れてください",
        ));
    }
    let row = store.insert_reading(
        book_id,
        r.started.as_str(),
        r.finished.as_ref().map(|d| d.as_str()),
    )?;
    Ok((201, reading_json(&row).to_string()))
}

fn finish_reading(store: &Store, id: &str, body: &str) -> Result<Response, String> {
    let Some(row) = parse_id(id).and_then(|id| store.find_reading(id).ok().flatten()) else {
        return Ok(error(404, "読んだ記録が見つかりません"));
    };
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let finished = match text_field(&obj, "finished", "読み終えた日") {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let date = match reading::validate_finish(&row.started, finished) {
        Ok(d) => d,
        Err(message) => return Ok(error(400, &message)),
    };
    if row.finished.is_some() {
        return Ok(error(409, "この読んだ記録は、すでに読み終えています"));
    }
    store.set_finished(row.id, date.as_str())?;
    let updated = ReadingRow { finished: Some(date.as_str().to_string()), ..row };
    Ok((200, reading_json(&updated).to_string()))
}

fn create_note(store: &Store, id: &str, body: &str) -> Result<Response, String> {
    let Some(row) = parse_id(id).and_then(|id| store.find_reading(id).ok().flatten()) else {
        return Ok(error(404, "読んだ記録が見つかりません"));
    };
    let obj = match parse_object(body) {
        Ok(o) => o,
        Err(r) => return Ok(r),
    };
    let text = match text_field(&obj, "text", "学んだこと") {
        Ok(v) => v,
        Err(r) => return Ok(r),
    };
    let text = match note::validate_note(text) {
        Ok(t) => t,
        Err(message) => return Ok(error(400, &message)),
    };
    let saved = store.insert_note(row.id, &text)?;
    Ok((201, note_json(&saved).to_string()))
}

fn delete_purchase(store: &Store, id: &str) -> Result<Response, String> {
    match parse_id(id) {
        Some(id) if store.delete_purchase(id)? => Ok((204, String::new())),
        _ => Ok(error(404, "買った記録が見つかりません")),
    }
}

fn delete_reading(store: &Store, id: &str) -> Result<Response, String> {
    match parse_id(id) {
        Some(id) if store.delete_reading(id)? => Ok((204, String::new())),
        _ => Ok(error(404, "読んだ記録が見つかりません")),
    }
}

/// 問い合わせ（`?` のあと）の `year` の値を、あるだけ集める。
fn year_values(path: &str) -> Vec<&str> {
    let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key == "year").then_some(value)
        })
        .collect()
}

fn yearly_stats(store: &Store, path: &str) -> Result<Response, String> {
    let year = match stats::parse_year(&year_values(path)) {
        Ok(y) => y,
        Err(message) => return Ok(error(400, &message)),
    };
    let (books_finished, readings_finished, spent) = store.yearly_stats(year)?;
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

fn list_books(store: &Store) -> Result<Response, String> {
    let books: Vec<Value> = store.list_books()?.iter().map(book_json).collect();
    Ok((200, Value::Array(books).to_string()))
}

fn get_book(store: &Store, id: &str) -> Result<Response, String> {
    let Some(id) = parse_id(id) else {
        return Ok(error(404, "本が見つかりません"));
    };
    match store.find_book(id)? {
        None => Ok(error(404, "本が見つかりません")),
        Some(b) => {
            let mut v = book_json(&b);
            v["purchases"] = Value::Array(
                store.list_purchases(id)?.iter().map(purchase_json).collect(),
            );
            let mut readings = Vec::new();
            for r in store.list_readings(id)? {
                let mut rv = reading_json(&r);
                rv["notes"] = Value::Array(store.list_notes(r.id)?.iter().map(note_json).collect());
                readings.push(rv);
            }
            v["readings"] = Value::Array(readings);
            Ok((200, v.to_string()))
        }
    }
}

fn delete_book(store: &Store, id: &str) -> Result<Response, String> {
    let Some(id) = parse_id(id) else {
        return Ok(error(404, "本が見つかりません"));
    };
    if store.find_book(id)?.is_none() {
        return Ok(error(404, "本が見つかりません"));
    }
    if store.book_has_records(id)? {
        return Ok(error(
            409,
            "買った記録か読んだ記録がある本は消せません。記録を消してから、もう一度お試しください",
        ));
    }
    store.delete_book(id)?;
    Ok((204, String::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_db() -> std::path::PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("readinglog-test-{}-{}.db", std::process::id(), n))
    }

    fn handler() -> (Handler, std::path::PathBuf) {
        let path = temp_db();
        let _ = std::fs::remove_file(&path);
        (Handler::new(&path).unwrap(), path)
    }

    fn json_of(body: &str) -> Value {
        serde_json::from_str(body).unwrap()
    }

    fn post_book(h: &Handler, title: &str, author: &str, isbn: Option<&str>) -> (u16, Value) {
        let mut body = json!({ "title": title, "author": author });
        if let Some(i) = isbn {
            body["isbn"] = json!(i);
        }
        let (s, b) = h.handle("POST", "/api/books", &body.to_string());
        (s, json_of(&b))
    }

    fn has_japanese(s: &str) -> bool {
        s.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c))
    }

    #[test]
    fn ac_0001_01_register_normalizes_isbn10() {
        let (h, _) = handler();
        let (s, b) = post_book(&h, "吾輩は猫である", "夏目漱石", Some("4-00-310101-4"));
        assert_eq!(s, 201);
        assert_eq!(b["isbn"], "9784003101018");
        let (s, list) = h.handle("GET", "/api/books", "");
        assert_eq!(s, 200);
        let list = json_of(&list);
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["isbn"], "9784003101018");
        assert_eq!(list[0]["title"], "吾輩は猫である");
    }

    #[test]
    fn ac_0001_02_isbn13_kept_and_missing_isbn_is_none() {
        let (h, _) = handler();
        let (s, b) = post_book(&h, "a", "b", Some("978-4-00-310101-8"));
        assert_eq!((s, &b["isbn"]), (201, &json!("9784003101018")));
        let (s, b) = post_book(&h, "a", "b", None);
        assert_eq!((s, &b["isbn"]), (201, &Value::Null));
        let (s, _) = h.handle("POST", "/api/books", r#"{"title":"a","author":"b","isbn":null}"#);
        assert_eq!(s, 201);
        let (_, list) = h.handle("GET", "/api/books", "");
        let isbns: Vec<Value> = json_of(&list)
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["isbn"].clone())
            .collect();
        assert_eq!(isbns, [json!("9784003101018"), Value::Null, Value::Null]);
    }

    #[test]
    fn empty_isbn_string_is_treated_as_no_isbn_and_text_is_trimmed() {
        let (h, _) = handler();
        let (s, b) = post_book(&h, "  題名  ", " 著者 ", Some("  "));
        assert_eq!(s, 201);
        assert_eq!(b["isbn"], Value::Null);
        assert_eq!((b["title"].as_str(), b["author"].as_str()), (Some("題名"), Some("著者")));
    }

    #[test]
    fn internal_errors_do_not_leak_details() {
        let (h, path) = handler();
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("DROP TABLE notes; DROP TABLE readings; DROP TABLE purchases; DROP TABLE books;")
            .unwrap();
        let (s, b) = h.handle("GET", "/api/books", "");
        assert_eq!(s, 500);
        let msg = json_of(&b)["error"].as_str().unwrap().to_string();
        assert!(has_japanese(&msg) && !msg.to_lowercase().contains("sql") && !msg.contains("no such table"));
    }

    #[test]
    fn ac_0001_03_invalid_input_is_400_with_japanese_message() {
        let (h, _) = handler();
        for (t, a, i, expect) in [
            ("", "b", None, "題名"),
            ("a", "", None, "著者"),
            ("   ", "b", None, "題名"),
            ("a", "b", Some("978400310"), "桁"),
            ("a", "b", Some("9784003101019"), "ISBN のチェックディジットが合いません"),
        ] {
            let (s, b) = post_book(&h, t, a, i);
            assert_eq!(s, 400);
            let msg = b["error"].as_str().unwrap();
            assert!(has_japanese(msg) && msg.contains(expect), "{msg}");
        }
        for body in ["", "{", "[]", r#"{"title":1,"author":"b"}"#, r#"{"title":"a","author":"b","isbn":5}"#] {
            assert_eq!(h.handle("POST", "/api/books", body).0, 400);
        }
        let (_, list) = h.handle("GET", "/api/books", "");
        assert_eq!(json_of(&list).as_array().unwrap().len(), 0);
    }

    #[test]
    fn ac_0001_04_list_is_in_registration_order() {
        let (h, _) = handler();
        post_book(&h, "A", "x", None);
        post_book(&h, "B", "x", None);
        let (s, list) = h.handle("GET", "/api/books?x=1", "");
        assert_eq!(s, 200);
        let titles: Vec<String> = json_of(&list)
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["title"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(titles, ["A", "B"]);
    }

    #[test]
    fn ac_0001_06_only_books_without_records_can_be_deleted() {
        let (h, path) = handler();
        let (_, plain) = post_book(&h, "a", "x", None);
        let (_, with_purchase) = post_book(&h, "b", "x", None);
        let (_, with_reading) = post_book(&h, "c", "x", None);
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, '2026-03-05', NULL, 100)",
            [with_purchase["id"].as_i64().unwrap()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO readings (book_id, started, finished) VALUES (?1, '2026-03-05', NULL)",
            [with_reading["id"].as_i64().unwrap()],
        )
        .unwrap();
        let del = |v: &Value| h.handle("DELETE", &format!("/api/books/{}", v["id"]), "");
        assert_eq!(del(&plain).0, 204);
        let (s, b) = del(&with_purchase);
        assert_eq!(s, 409);
        assert!(has_japanese(json_of(&b)["error"].as_str().unwrap()));
        assert_eq!(del(&with_reading).0, 409);
        assert_eq!(h.handle("DELETE", "/api/books/9999", "").0, 404);
        assert_eq!(h.handle("DELETE", "/api/books/abc", "").0, 404);
        let (_, list) = h.handle("GET", "/api/books", "");
        assert_eq!(json_of(&list).as_array().unwrap().len(), 2);
        assert_eq!(h.handle("GET", &format!("/api/books/{}", plain["id"]), "").0, 404);
    }

    #[test]
    fn ac_0001_09_duplicates_allowed_and_x_isbn10_normalized() {
        let (h, _) = handler();
        let (s1, b1) = post_book(&h, "a", "b", Some("4003101014"));
        let (s2, b2) = post_book(&h, "a", "b", Some("4003101014"));
        assert_eq!((s1, s2), (201, 201));
        assert_ne!(b1["id"], b2["id"]);
        let (s, b) = post_book(&h, "a", "b", Some("0-8044-2957-X"));
        assert_eq!(s, 201);
        assert_eq!(b["isbn"], "9780804429573");
        let (_, list) = h.handle("GET", "/api/books", "");
        let list = json_of(&list);
        assert_eq!(list.as_array().unwrap().len(), 3);
        assert_eq!(list[0]["title"], list[1]["title"]);
        assert_eq!(post_book(&h, "a", "b", Some("0-8044-2957-x")).0, 400);
    }

    // ---- FEAT-0002 ----

    fn call(h: &Handler, method: &str, path: &str, body: Value) -> (u16, Value) {
        let (s, b) = h.handle(method, path, &body.to_string());
        (s, if b.is_empty() { Value::Null } else { json_of(&b) })
    }

    fn new_book(h: &Handler) -> i64 {
        post_book(h, "本", "著者", None).1["id"].as_i64().unwrap()
    }

    fn detail(h: &Handler, book: i64) -> Value {
        let (s, b) = h.handle("GET", &format!("/api/books/{book}"), "");
        assert_eq!(s, 200);
        json_of(&b)
    }

    fn add_reading(h: &Handler, book: i64, started: &str, finished: Option<&str>) -> (u16, Value) {
        call(h, "POST", &format!("/api/books/{book}/readings"), json!({ "started": started, "finished": finished }))
    }

    fn is_japanese_error(v: &Value) -> bool {
        v["error"].as_str().map(has_japanese).unwrap_or(false)
    }

    #[test]
    fn ac_0002_01_purchases_are_recorded_with_optional_place() {
        let (h, _) = handler();
        let book = new_book(&h);
        let path = format!("/api/books/{book}/purchases");
        let (s, p) = call(&h, "POST", &path, json!({ "date": "2026-03-05", "place": "駅前の書店", "price": 1500 }));
        assert_eq!(s, 201);
        assert_eq!(p["book_id"], book);
        assert_eq!((p["date"].as_str(), p["place"].as_str(), p["price"].as_i64()), (Some("2026-03-05"), Some("駅前の書店"), Some(1500)));
        let (s, p) = call(&h, "POST", &path, json!({ "date": "2026-03-06", "price": 800 }));
        assert_eq!((s, &p["place"]), (201, &Value::Null));
        let (_, p) = call(&h, "POST", &path, json!({ "date": "2026-03-07", "place": "  ", "price": 1 }));
        assert_eq!(p["place"], Value::Null);
        let (_, p) = call(&h, "POST", &path, json!({ "date": "2026-03-08", "place": " 古書店 ", "price": 1 }));
        assert_eq!(p["place"], "古書店");
        let d = detail(&h, book);
        assert_eq!(d["purchases"].as_array().unwrap().len(), 4);
        assert_eq!(d["purchases"][0]["price"], 1500);
    }

    #[test]
    fn ac_0002_02_unknown_book_is_404() {
        let (h, _) = handler();
        let ok_purchase = json!({ "date": "2026-03-05", "price": 1 });
        assert_eq!(call(&h, "POST", "/api/books/999/purchases", ok_purchase).0, 404);
        assert_eq!(add_reading(&h, 999, "2026-03-05", None).0, 404);
        assert_eq!(call(&h, "POST", "/api/books/abc/readings", json!({})).0, 404);
        // 無い本には、入力が誤りでも 404（404 が先）
        assert_eq!(call(&h, "POST", "/api/books/999/purchases", json!({})).0, 404);
    }

    #[test]
    fn ac_0002_03_invalid_purchases_are_400() {
        let (h, _) = handler();
        let book = new_book(&h);
        let path = format!("/api/books/{book}/purchases");
        let bad = [
            json!({ "price": 100 }),
            json!({ "date": "2026-02-30", "price": 100 }),
            json!({ "date": "2026/03/05", "price": 100 }),
            json!({ "date": "2026-03-05", "price": -1 }),
            json!({ "date": "2026-03-05", "price": 1.5 }),
            json!({ "date": "2026-03-05", "price": "abc" }),
            json!({ "date": "2026-03-05", "price": "1500" }),
            json!({ "date": "2026-03-05", "price": null }),
            json!({ "date": "2026-03-05" }),
            json!({ "date": 20260305, "price": 100 }),
        ];
        for body in bad {
            let (s, v) = call(&h, "POST", &path, body.clone());
            assert_eq!(s, 400, "{body}");
            assert!(is_japanese_error(&v), "{body}");
        }
        assert_eq!(h.handle("POST", &path, "{").0, 400);
        assert_eq!(detail(&h, book)["purchases"].as_array().unwrap().len(), 0);
        assert_eq!(call(&h, "POST", &path, json!({ "date": "2026-03-05", "price": 0 })).0, 201);
    }

    #[test]
    fn ac_0002_04_future_dates_are_accepted() {
        let (h, _) = handler();
        let book = new_book(&h);
        let path = format!("/api/books/{book}/purchases");
        assert_eq!(call(&h, "POST", &path, json!({ "date": "2099-01-01", "price": 0 })).0, 201);
        assert_eq!(add_reading(&h, book, "2099-02-01", Some("2099-03-01")).0, 201);
    }

    #[test]
    fn ac_0002_05_reading_dates_are_checked() {
        let (h, _) = handler();
        let book = new_book(&h);
        let path = format!("/api/books/{book}/purchases");
        call(&h, "POST", &path, json!({ "date": "2026-03-05", "price": 100 }));
        // 買った日より前の読み始めは可。読み終えていない記録になる
        let (s, early) = add_reading(&h, book, "2026-03-01", None);
        assert_eq!((s, early["started"].as_str()), (201, Some("2026-03-01")));
        assert_eq!(detail(&h, book)["readings"][0]["started"], "2026-03-01");
        let other = new_book(&h);
        assert_eq!(add_reading(&h, other, "2026-03-05", Some("2026-03-05")).0, 201);
        let third = new_book(&h);
        for (started, finished) in [
            (Value::Null, Value::Null),
            (json!("2026-02-30"), Value::Null),
            (json!("2026-03-05"), json!("2026-03-04")),
            (json!("2026-03-05"), json!("2026-02-30")),
            (json!("2026-03-05"), json!("abc")),
            (json!(5), Value::Null),
        ] {
            let (s, v) = call(&h, "POST", &format!("/api/books/{third}/readings"), json!({ "started": started, "finished": finished }));
            assert_eq!(s, 400, "{started} {finished}");
            assert!(is_japanese_error(&v));
        }
        assert_eq!(h.handle("POST", &format!("/api/books/{third}/readings"), "{}").0, 400);
        assert_eq!(detail(&h, third)["readings"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn ac_0002_06_second_unfinished_reading_is_409_and_input_errors_win() {
        let (h, _) = handler();
        let open_book = new_book(&h);
        let done_book = new_book(&h);
        add_reading(&h, open_book, "2026-03-01", None);
        add_reading(&h, done_book, "2026-03-01", Some("2026-03-02"));
        let (s, v) = add_reading(&h, open_book, "2026-04-01", None);
        assert_eq!(s, 409);
        assert!(is_japanese_error(&v));
        assert_eq!(add_reading(&h, open_book, "2026-04-01", Some("2026-04-02")).0, 409);
        assert_eq!(add_reading(&h, done_book, "2026-04-01", None).0, 201);
        assert_eq!(add_reading(&h, done_book, "2026-05-01", None).0, 409);
        // 入力の誤りは、状態（409）より先に 400
        assert_eq!(add_reading(&h, open_book, "2026-04-02", Some("2026-04-01")).0, 400);
        assert_eq!(detail(&h, open_book)["readings"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn ac_0002_07_finish_date_can_be_added_later() {
        let (h, _) = handler();
        let book = new_book(&h);
        let (_, r) = add_reading(&h, book, "2026-03-01", None);
        let id = r["id"].as_i64().unwrap();
        let path = format!("/api/readings/{id}");
        for bad in [json!("2026-02-28"), json!("2026-02-30"), json!("abc")] {
            let (s, v) = call(&h, "PATCH", &path, json!({ "finished": bad }));
            assert_eq!(s, 400, "{bad}");
            assert!(is_japanese_error(&v));
        }
        assert_eq!(call(&h, "PATCH", &path, json!({})).0, 400);
        assert_eq!(detail(&h, book)["readings"][0]["finished"], Value::Null);
        let (s, v) = call(&h, "PATCH", &path, json!({ "finished": "2026-03-10" }));
        assert_eq!(s, 200);
        assert_eq!((v["id"].as_i64(), v["finished"].as_str()), (Some(id), Some("2026-03-10")));
        assert_eq!(detail(&h, book)["readings"][0]["finished"], "2026-03-10");
        // 既に読み終えた記録は 409。日は変わらない。誤った日付は 409 より先に 400
        let (s, v) = call(&h, "PATCH", &path, json!({ "finished": "2026-03-20" }));
        assert_eq!(s, 409);
        assert!(is_japanese_error(&v));
        assert_eq!(call(&h, "PATCH", &path, json!({ "finished": "2026-02-01" })).0, 400);
        assert_eq!(detail(&h, book)["readings"][0]["finished"], "2026-03-10");
        assert_eq!(call(&h, "PATCH", "/api/readings/9999", json!({ "finished": "2026-03-10" })).0, 404);
        // 読み終えれば、新しい記録を加えられる
        assert_eq!(add_reading(&h, book, "2026-04-01", None).0, 201);
    }

    #[test]
    fn ac_0002_08_notes_can_be_added_to_any_reading() {
        let (h, _) = handler();
        let book = new_book(&h);
        let (_, done) = add_reading(&h, book, "2026-03-01", Some("2026-03-02"));
        let (_, open) = add_reading(&h, book, "2026-04-01", None);
        for r in [&done, &open] {
            let path = format!("/api/readings/{}/notes", r["id"]);
            let (s, n) = call(&h, "POST", &path, json!({ "text": "学んだこと" }));
            assert_eq!(s, 201);
            assert_eq!((n["reading_id"].as_i64(), n["text"].as_str()), (r["id"].as_i64(), Some("学んだこと")));
        }
        let path = format!("/api/readings/{}/notes", open["id"]);
        for body in [json!({ "text": "" }), json!({ "text": "  " }), json!({}), json!({ "text": 5 })] {
            assert_eq!(call(&h, "POST", &path, body).0, 400);
        }
        assert_eq!(call(&h, "POST", "/api/readings/9999/notes", json!({ "text": "x" })).0, 404);
        let (_, trimmed) = call(&h, "POST", &path, json!({ "text": "  前後の空白  " }));
        assert_eq!(trimmed["text"], "前後の空白");
        let d = detail(&h, book);
        assert_eq!(d["readings"][0]["notes"].as_array().unwrap().len(), 1);
        assert_eq!(d["readings"][1]["notes"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn ac_0002_09_purchases_and_readings_can_be_deleted() {
        let (h, path) = handler();
        let count_notes = || -> i64 {
            rusqlite::Connection::open(&path)
                .unwrap()
                .query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))
                .unwrap()
        };
        let book = new_book(&h);
        let (_, p) = call(&h, "POST", &format!("/api/books/{book}/purchases"), json!({ "date": "2026-03-05", "price": 1 }));
        let (_, r) = add_reading(&h, book, "2026-03-01", None);
        call(&h, "POST", &format!("/api/readings/{}/notes", r["id"]), json!({ "text": "メモ" }));
        assert_eq!(h.handle("DELETE", &format!("/api/books/{book}"), "").0, 409);
        assert_eq!(h.handle("DELETE", &format!("/api/purchases/{}", p["id"]), "").0, 204);
        assert_eq!(h.handle("DELETE", &format!("/api/purchases/{}", p["id"]), "").0, 404);
        assert_eq!(count_notes(), 1);
        assert_eq!(h.handle("DELETE", &format!("/api/readings/{}", r["id"]), "").0, 204);
        assert_eq!(count_notes(), 0);
        assert_eq!(h.handle("DELETE", &format!("/api/readings/{}", r["id"]), "").0, 404);
        assert_eq!(h.handle("DELETE", "/api/readings/abc", "").0, 404);
        assert_eq!(call(&h, "POST", &format!("/api/readings/{}/notes", r["id"]), json!({ "text": "x" })).0, 404);
        let d = detail(&h, book);
        assert_eq!((d["purchases"].as_array().unwrap().len(), d["readings"].as_array().unwrap().len()), (0, 0));
        assert_eq!(h.handle("DELETE", &format!("/api/books/{book}"), "").0, 204);
    }

    #[test]
    fn ac_0002_10_history_is_ordered_by_date() {
        let (h, _) = handler();
        let book = new_book(&h);
        let path = format!("/api/books/{book}/purchases");
        call(&h, "POST", &path, json!({ "date": "2026-05-01", "price": 1 }));
        call(&h, "POST", &path, json!({ "date": "2026-03-05", "price": 2 }));
        let (_, late) = add_reading(&h, book, "2026-06-01", Some("2026-06-02"));
        let (_, early) = add_reading(&h, book, "2026-04-01", Some("2026-04-02"));
        let (_, same) = add_reading(&h, book, "2026-04-01", Some("2026-04-03"));
        let note_path = format!("/api/readings/{}/notes", early["id"]);
        call(&h, "POST", &note_path, json!({ "text": "一つ目" }));
        call(&h, "POST", &note_path, json!({ "text": "二つ目" }));
        let d = detail(&h, book);
        let dates: Vec<&str> = d["purchases"].as_array().unwrap().iter().map(|p| p["date"].as_str().unwrap()).collect();
        assert_eq!(dates, ["2026-03-05", "2026-05-01"]);
        let ids: Vec<i64> = d["readings"].as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, [early["id"].as_i64().unwrap(), same["id"].as_i64().unwrap(), late["id"].as_i64().unwrap()]);
        let notes: Vec<&str> = d["readings"][0]["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
        assert_eq!(notes, ["一つ目", "二つ目"]);
        assert_eq!(d["readings"][1]["notes"].as_array().unwrap().len(), 0);
    }

    // ---- FEAT-0003 ----

    fn buy(h: &Handler, book: i64, date: &str, price: i64) {
        let (s, _) = call(h, "POST", &format!("/api/books/{book}/purchases"), json!({ "date": date, "price": price }));
        assert_eq!(s, 201);
    }

    fn read(h: &Handler, book: i64, started: &str, finished: Option<&str>) {
        let (s, _) = add_reading(h, book, started, finished);
        assert_eq!(s, 201);
    }

    #[test]
    fn ac_0003_01_yearly_totals_are_counted_by_finished_and_purchase_year() {
        let (h, _) = handler();
        let (a, b, c) = (new_book(&h), new_book(&h), new_book(&h));
        read(&h, a, "2026-01-01", Some("2026-01-10"));
        read(&h, a, "2026-12-01", Some("2026-12-31"));
        read(&h, a, "2027-01-01", None);
        read(&h, b, "2026-05-01", Some("2026-06-01"));
        read(&h, c, "2025-12-01", Some("2025-12-31"));
        buy(&h, a, "2026-02-01", 1500);
        buy(&h, a, "2026-02-01", 800);
        buy(&h, b, "2025-12-31", 1000);
        let (s, body) = h.handle("GET", "/api/stats/yearly?year=2026", "");
        assert_eq!(s, 200);
        assert_eq!(
            json_of(&body),
            json!({ "year": 2026, "books_finished": 2, "readings_finished": 3, "spent": 2300 })
        );
        let (_, body) = h.handle("GET", "/api/stats/yearly?year=2025", "");
        assert_eq!(
            json_of(&body),
            json!({ "year": 2025, "books_finished": 1, "readings_finished": 1, "spent": 1000 })
        );
        let (s, body) = h.handle("GET", "/api/stats/yearly?year=2099", "");
        assert_eq!(s, 200);
        assert_eq!(
            json_of(&body),
            json!({ "year": 2099, "books_finished": 0, "readings_finished": 0, "spent": 0 })
        );
    }

    #[test]
    fn ac_0003_02_same_book_finished_twice_counts_once_as_book() {
        let (h, _) = handler();
        let a = new_book(&h);
        read(&h, a, "2026-01-01", Some("2026-01-10"));
        read(&h, a, "2026-02-01", Some("2026-02-10"));
        let (_, body) = h.handle("GET", "/api/stats/yearly?year=2026", "");
        let v = json_of(&body);
        assert_eq!((v["books_finished"].as_i64(), v["readings_finished"].as_i64()), (Some(1), Some(2)));
    }

    #[test]
    fn ac_0003_03_invalid_years_are_400() {
        let (h, _) = handler();
        for path in [
            "/api/stats/yearly",
            "/api/stats/yearly?",
            "/api/stats/yearly?year=",
            "/api/stats/yearly?year=abc",
            "/api/stats/yearly?year=20",
            "/api/stats/yearly?year=999",
            "/api/stats/yearly?year=0999",
            "/api/stats/yearly?year=10000",
            "/api/stats/yearly?year=2026.5",
            "/api/stats/yearly?year=-2026",
            "/api/stats/yearly?year=2026&year=2025",
            "/api/stats/yearly?y=2026",
        ] {
            let (s, body) = h.handle("GET", path, "");
            assert_eq!(s, 400, "{path}");
            assert!(is_japanese_error(&json_of(&body)), "{path}");
        }
        assert_eq!(h.handle("GET", "/api/stats/yearly?year=1000", "").0, 200);
        assert_eq!(h.handle("GET", "/api/stats/yearly?year=9999", "").0, 200);
        assert_eq!(h.handle("GET", "/api/stats/yearly?x=1&year=2026", "").0, 200);
    }
}
