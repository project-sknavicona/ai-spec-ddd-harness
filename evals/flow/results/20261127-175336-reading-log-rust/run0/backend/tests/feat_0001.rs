//! FEAT-0001 本の登録・一覧・削除

use readinglog::acceptance::Handler;
use serde_json::{json, Value};

struct Env {
    handler: Handler,
    db: std::path::PathBuf,
    _dir: tempdir::Dir,
}

mod tempdir {
    pub struct Dir(pub std::path::PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn env(name: &str) -> Env {
    let dir = std::env::temp_dir().join(format!("readinglog-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("test.db");
    let handler = Handler::new(&db).unwrap();
    Env { handler, db, _dir: tempdir::Dir(dir) }
}

fn call(e: &Env, method: &str, path: &str, body: Value) -> (u16, Value) {
    let b = if body.is_null() { String::new() } else { body.to_string() };
    let (status, text) = e.handler.handle(method, path, &b);
    let v = if text.is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap() };
    (status, v)
}

fn register(e: &Env, title: &str, author: &str) -> i64 {
    let (s, v) = call(e, "POST", "/api/books", json!({"title": title, "author": author}));
    assert_eq!(s, 201);
    v["id"].as_i64().unwrap()
}

/// 履歴の表を直接書く（買った記録・読んだ記録の API は別の機能仕様）
fn sql(e: &Env, q: &str) {
    let conn = rusqlite::Connection::open(&e.db).unwrap();
    conn.execute_batch(q).unwrap();
}

// AC-0001-01
#[test]
fn ac_0001_01_register_book_with_isbn() {
    let e = env("0001-01");
    let (s, v) = call(
        &e,
        "POST",
        "/api/books",
        json!({"title": "吾輩は猫である", "author": "夏目漱石", "isbn": "9784000000000"}),
    );
    assert_eq!(s, 201);
    assert_eq!(v["title"], "吾輩は猫である");
    assert_eq!(v["author"], "夏目漱石");
    assert_eq!(v["isbn"], "9784000000000");
    let id = v["id"].as_i64().unwrap();
    let (s, got) = call(&e, "GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    assert_eq!(got["id"], v["id"]);
    assert_eq!(got["title"], "吾輩は猫である");
    assert_eq!(got["author"], "夏目漱石");
    assert_eq!(got["isbn"], "9784000000000");
}

// AC-0001-02
#[test]
fn ac_0001_02_register_without_isbn_and_duplicates() {
    let e = env("0001-02");
    let (s1, v1) = call(&e, "POST", "/api/books", json!({"title": "坊っちゃん", "author": "夏目漱石"}));
    let (s2, v2) = call(&e, "POST", "/api/books", json!({"title": "坊っちゃん", "author": "夏目漱石"}));
    assert_eq!((s1, s2), (201, 201));
    assert_ne!(v1["id"], v2["id"]);
    for v in [&v1, &v2] {
        assert_eq!(v["title"], "坊っちゃん");
        assert_eq!(v["author"], "夏目漱石");
        assert!(v["isbn"].is_null());
    }
    let (_, list) = call(&e, "GET", "/api/books", Value::Null);
    assert_eq!(list.as_array().unwrap().len(), 2);
}

// AC-0001-03
#[test]
fn ac_0001_03_list_in_registration_order() {
    let e = env("0001-03");
    let (s, v) = call(&e, "GET", "/api/books", Value::Null);
    assert_eq!(s, 200);
    assert_eq!(v, json!([]));
    register(&e, "A", "a");
    register(&e, "B", "b");
    let (s, v) = call(&e, "GET", "/api/books?x=1", Value::Null);
    assert_eq!(s, 200);
    let titles: Vec<&str> = v.as_array().unwrap().iter().map(|b| b["title"].as_str().unwrap()).collect();
    assert_eq!(titles, vec!["A", "B"]);
    // A を削除して C を登録しても、登録の古い順（B、C）になる
    let a = v[0]["id"].as_i64().unwrap();
    assert_eq!(call(&e, "DELETE", &format!("/api/books/{a}"), Value::Null).0, 204);
    register(&e, "C", "c");
    let (_, v) = call(&e, "GET", "/api/books", Value::Null);
    let titles: Vec<&str> = v.as_array().unwrap().iter().map(|b| b["title"].as_str().unwrap()).collect();
    assert_eq!(titles, vec!["B", "C"]);
}

// AC-0001-04
#[test]
fn ac_0001_04_delete_book_without_records() {
    let e = env("0001-04");
    let id = register(&e, "A", "a");
    let (s, v) = call(&e, "DELETE", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 204);
    assert!(v.is_null());
    let (s, _) = call(&e, "GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 404);
    let (_, list) = call(&e, "GET", "/api/books", Value::Null);
    assert_eq!(list, json!([]));
}

// AC-0001-05
#[test]
fn ac_0001_05_cannot_delete_book_with_records() {
    let e = env("0001-05");
    let with_purchase = register(&e, "A", "a");
    let with_reading = register(&e, "B", "b");
    sql(
        &e,
        &format!(
            "INSERT INTO purchases (book_id, date, place, price) VALUES ({with_purchase}, '2026-03-01', '書店', 1000);
             INSERT INTO readings (book_id, started, finished) VALUES ({with_reading}, '2026-04-01', NULL);"
        ),
    );
    for id in [with_purchase, with_reading] {
        let (s, _) = call(&e, "DELETE", &format!("/api/books/{id}"), Value::Null);
        assert_eq!(s, 409);
        let (s, _) = call(&e, "GET", &format!("/api/books/{id}"), Value::Null);
        assert_eq!(s, 200);
    }
    let (_, got) = call(&e, "GET", &format!("/api/books/{with_purchase}"), Value::Null);
    assert_eq!(got["purchases"].as_array().unwrap().len(), 1);
    let (_, got) = call(&e, "GET", &format!("/api/books/{with_reading}"), Value::Null);
    assert_eq!(got["readings"].as_array().unwrap().len(), 1);
}

// AC-0001-06
#[test]
fn ac_0001_06_reject_invalid_registration() {
    let e = env("0001-06");
    let bad = [
        json!({"author": "a"}),
        json!({"title": "  ", "author": "a"}),
        json!({"title": "t"}),
    ];
    for b in bad {
        let (s, _) = call(&e, "POST", "/api/books", b);
        assert_eq!(s, 400);
    }
    let (s, _) = e.handler.handle("POST", "/api/books", "これは JSON ではない");
    assert_eq!(s, 400);
    let (_, v) = call(&e, "GET", "/api/books", Value::Null);
    assert_eq!(v, json!([]));
}

// AC-0001-07
#[test]
fn ac_0001_07_missing_book_is_404() {
    let e = env("0001-07");
    let (s, _) = call(&e, "DELETE", "/api/books/999", Value::Null);
    assert_eq!(s, 404);
    let (s, _) = call(&e, "GET", "/api/books/999", Value::Null);
    assert_eq!(s, 404);
}

// AC-0001-08
#[test]
fn ac_0001_08_book_detail_with_records() {
    let e = env("0001-08");
    let id = register(&e, "A", "a");
    let empty = register(&e, "B", "b");
    sql(
        &e,
        &format!(
            "INSERT INTO purchases (book_id, date, place, price) VALUES ({id}, '2026-03-01', '書店', 1000);
             INSERT INTO readings (id, book_id, started, finished) VALUES (50, {id}, '2026-04-01', '2026-04-10');
             INSERT INTO notes (reading_id, text) VALUES (50, '余白の使い方');"
        ),
    );
    let (s, v) = call(&e, "GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    assert_eq!(v["id"], id);
    assert_eq!(v["title"], "A");
    assert_eq!(v["author"], "a");
    assert!(v["isbn"].is_null());
    assert_eq!(v["purchases"].as_array().unwrap().len(), 1);
    assert_eq!(v["purchases"][0]["price"], 1000);
    assert_eq!(v["readings"].as_array().unwrap().len(), 1);
    assert_eq!(v["readings"][0]["finished"], "2026-04-10");
    assert_eq!(v["readings"][0]["notes"].as_array().unwrap().len(), 1);
    assert_eq!(v["readings"][0]["notes"][0]["text"], "余白の使い方");
    let (_, v) = call(&e, "GET", &format!("/api/books/{empty}"), Value::Null);
    assert_eq!(v["purchases"], json!([]));
    assert_eq!(v["readings"], json!([]));
}

// AC-0001-09
#[test]
fn ac_0001_09_invalid_types_and_ids() {
    let e = env("0001-09");
    let (s, _) = call(&e, "POST", "/api/books", json!({"title": 5, "author": "a"}));
    assert_eq!(s, 400);
    let (s, _) = call(&e, "POST", "/api/books", json!({"title": "t", "author": "   "}));
    assert_eq!(s, 400);
    let (s, _) = call(&e, "GET", "/api/books/abc", Value::Null);
    assert_eq!(s, 404);
    let (s, _) = call(&e, "DELETE", "/api/books/abc", Value::Null);
    assert_eq!(s, 404);
    let (_, v) = call(&e, "GET", "/api/books", Value::Null);
    assert_eq!(v, json!([]));
}

// AC-0001-09（AI が決めた細部：detail/FEAT-0001.md）
#[test]
fn ac_0001_09_detail_trim_isbn_type_non_object_and_id_form() {
    let e = env("0001-09b");
    let (s, v) = call(&e, "POST", "/api/books", json!({"title": " A ", "author": "\tb\n"}));
    assert_eq!(s, 201);
    assert_eq!(v["title"], "A");
    assert_eq!(v["author"], "b");
    let id = v["id"].as_i64().unwrap();
    let (s, _) = call(&e, "POST", "/api/books", json!({"title": "t", "author": "a", "isbn": 123}));
    assert_eq!(s, 400);
    for body in ["[]", "null", "5"] {
        assert_eq!(e.handler.handle("POST", "/api/books", body).0, 400);
    }
    // id は数字だけを受け付ける（007・+1・-1 は 404）
    for p in [format!("007"), format!("+{id}"), "-1".to_string()] {
        let (s, _) = call(&e, "GET", &format!("/api/books/{p}"), Value::Null);
        assert_eq!(s, 404, "{p}");
    }
    let (_, list) = call(&e, "GET", "/api/books", Value::Null);
    assert_eq!(list.as_array().unwrap().len(), 1);
}
