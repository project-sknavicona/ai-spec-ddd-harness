//! FEAT-0001 本の登録・一覧・削除（API の受入基準）
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn db_path() -> PathBuf {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-feat0001-{}-{}.sqlite3", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    p
}

fn handler() -> (Handler, PathBuf) {
    let p = db_path();
    (Handler::new(&p).unwrap(), p)
}

fn post_book(h: &Handler, body: Value) -> (u16, Value) {
    let (s, b) = h.handle("POST", "/api/books", &body.to_string());
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

fn list(h: &Handler) -> Vec<Value> {
    let (s, b) = h.handle("GET", "/api/books", "");
    assert_eq!(s, 200);
    serde_json::from_str::<Value>(&b).unwrap().as_array().unwrap().clone()
}

// AC-0001-01
#[test]
fn ac_0001_01_register_a_book() {
    let (h, _) = handler();
    let (s, b) = post_book(&h, json!({"title": "吾輩は猫である", "author": "夏目漱石"}));
    assert_eq!(s, 201);
    assert_eq!(b["title"], "吾輩は猫である");
    assert_eq!(b["author"], "夏目漱石");
    assert!(b["id"].is_i64());
    assert!(b["isbn"].is_null());
    assert_eq!(list(&h).len(), 1);
}

// AC-0001-02
#[test]
fn ac_0001_02_empty_title_or_author_is_rejected() {
    let (h, _) = handler();
    for (body, word) in [
        (json!({"title": "", "author": "著者"}), "題名"),
        (json!({"title": "題名", "author": ""}), "著者"),
        (json!({"title": "   ", "author": "著者"}), "題名"),
        (json!({"title": "題名", "author": "   "}), "著者"),
        (json!({"author": "著者"}), "題名"),
    ] {
        let (s, b) = post_book(&h, body);
        assert_eq!(s, 400);
        assert!(b["error"].as_str().unwrap().contains(word));
    }
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-03
#[test]
fn ac_0001_03_isbn_is_normalized_to_13_digits() {
    for isbn in ["978-0-306-40615-7", "9780306406157", "0306406152", "0-306-40615-2"] {
        let (h, _) = handler();
        let (s, b) = post_book(&h, json!({"title": "t", "author": "a", "isbn": isbn}));
        assert_eq!(s, 201, "{isbn}");
        assert_eq!(b["isbn"], "9780306406157", "{isbn}");
    }
}

// AC-0001-04
#[test]
fn ac_0001_04_isbn10_ending_with_x() {
    for isbn in ["080442957X", "080442957x"] {
        let (h, _) = handler();
        let (s, b) = post_book(&h, json!({"title": "t", "author": "a", "isbn": isbn}));
        assert_eq!(s, 201, "{isbn}");
        assert_eq!(b["isbn"], "9780804429573", "{isbn}");
    }
}

// AC-0001-05
#[test]
fn ac_0001_05_invalid_isbn_is_rejected() {
    let (h, _) = handler();
    for isbn in ["9780306406158", "12345", "９７８０３０６４０６１５７", "97803064061ab"] {
        let (s, b) = post_book(&h, json!({"title": "t", "author": "a", "isbn": isbn}));
        assert_eq!(s, 400, "{isbn}");
        if isbn == "9780306406158" {
            assert!(b["error"].as_str().unwrap().contains("チェックディジット"));
        }
    }
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-06
#[test]
fn ac_0001_06_duplicate_isbn_conflicts_but_missing_isbn_does_not() {
    let (h, _) = handler();
    assert_eq!(post_book(&h, json!({"title": "t", "author": "a", "isbn": "9780306406157"})).0, 201);
    assert_eq!(post_book(&h, json!({"title": "u", "author": "b", "isbn": "0-306-40615-2"})).0, 409);
    assert_eq!(list(&h).len(), 1);
    assert_eq!(post_book(&h, json!({"title": "x", "author": "a"})).0, 201);
    assert_eq!(post_book(&h, json!({"title": "y", "author": "a"})).0, 201);
    assert_eq!(list(&h).len(), 3);
}

// AC-0001-13
#[test]
fn ac_0001_13_omitted_isbn_forms() {
    let bodies = [
        json!({"title": "t", "author": "a"}),
        json!({"title": "t", "author": "a", "isbn": null}),
        json!({"title": "t", "author": "a", "isbn": ""}),
        json!({"title": "t", "author": "a", "isbn": "   "}),
    ];
    for body in bodies {
        let (h, _) = handler();
        let (s, b) = post_book(&h, body);
        assert_eq!(s, 201);
        assert!(b["isbn"].is_null());
    }
}

// AC-0001-09（API の部分：記録の無い本は 204 で消える）
#[test]
fn ac_0001_09_delete_a_book_without_records() {
    let (h, _) = handler();
    let (_, b) = post_book(&h, json!({"title": "t", "author": "a"}));
    let id = b["id"].as_i64().unwrap();
    let (s, body) = h.handle("DELETE", &format!("/api/books/{id}"), "");
    assert_eq!((s, body.as_str()), (204, ""));
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-11
#[test]
fn ac_0001_11_book_with_records_cannot_be_deleted() {
    let (h, p) = handler();
    let (_, a) = post_book(&h, json!({"title": "買った本", "author": "a"}));
    let (_, b) = post_book(&h, json!({"title": "読んだ本", "author": "a"}));
    let (aid, bid) = (a["id"].as_i64().unwrap(), b["id"].as_i64().unwrap());
    let c = rusqlite::Connection::open(&p).unwrap();
    c.execute("INSERT INTO purchases (book_id, date, place, price) VALUES (?1, '2026-03-05', '書店', 1500)", [aid]).unwrap();
    c.execute("INSERT INTO readings (book_id, started, finished) VALUES (?1, '2026-04-01', NULL)", [bid]).unwrap();
    for id in [aid, bid] {
        let (s, body) = h.handle("DELETE", &format!("/api/books/{id}"), "");
        assert_eq!(s, 409);
        assert!(body.contains("消せません"));
    }
    assert_eq!(list(&h).len(), 2);
    let (s, body) = h.handle("GET", &format!("/api/books/{aid}"), "");
    assert_eq!(s, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["purchases"].as_array().unwrap().len(), 1);
    let (_, body) = h.handle("GET", &format!("/api/books/{bid}"), "");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["readings"].as_array().unwrap().len(), 1);
}

// AC-0001-12（detail の決めたこと：JSON でない本文は 400、数字でない id は 404、許されない操作は 405、無い URL は 404）
#[test]
fn ac_0001_12_malformed_requests() {
    let (h, _) = handler();
    assert_eq!(h.handle("POST", "/api/books", "これは JSON ではない").0, 400);
    assert_eq!(h.handle("POST", "/api/books", "[1]").0, 400);
    assert_eq!(h.handle("POST", "/api/books", &json!({"title": 1, "author": "a"}).to_string()).0, 400);
    assert_eq!(h.handle("GET", "/api/books/abc", "").0, 404);
    assert_eq!(h.handle("PUT", "/api/books", "").0, 405);
    assert_eq!(h.handle("PATCH", "/api/books/1", "").0, 405);
    let (s, body) = h.handle("GET", "/api/unknown", "");
    assert_eq!(s, 404);
    assert!(body.contains("error"));
}

// AC-0001-12
#[test]
fn ac_0001_12_unknown_id_is_404() {
    let (h, _) = handler();
    assert_eq!(h.handle("DELETE", "/api/books/999", "").0, 404);
    assert_eq!(h.handle("GET", "/api/books/999", "").0, 404);
}

// AC-0001-08（API の部分：本の詳細は題名と ISBN と記録の配列を返す）
#[test]
fn ac_0001_08_book_detail_has_arrays() {
    let (h, _) = handler();
    let (_, b) = post_book(&h, json!({"title": "t", "author": "a", "isbn": "9780306406157"}));
    let id = b["id"].as_i64().unwrap();
    let (s, body) = h.handle("GET", &format!("/api/books/{id}?x=1"), "");
    assert_eq!(s, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["isbn"], "9780306406157");
    assert_eq!(v["purchases"], json!([]));
    assert_eq!(v["readings"], json!([]));
}
