//! FEAT-0001 本の登録・一覧・削除 の受入テスト（HTTP は使わず、入口の Handler を直接呼ぶ）。
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn db_path() -> PathBuf {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f1-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    p
}

struct T {
    h: Handler,
    path: PathBuf,
}

impl T {
    fn new() -> T {
        let path = db_path();
        T { h: Handler::new(&path).unwrap(), path }
    }
    fn call(&self, m: &str, p: &str, body: Value) -> (u16, Value) {
        let b = if body.is_null() { String::new() } else { body.to_string() };
        let (s, out) = self.h.handle(m, p, &b);
        let v = if out.is_empty() { Value::Null } else { serde_json::from_str(&out).unwrap() };
        (s, v)
    }
    fn raw(&self, m: &str, p: &str, body: &str) -> (u16, String) {
        self.h.handle(m, p, body)
    }
    fn add(&self, title: &str) -> i64 {
        let (s, v) = self.call("POST", "/api/books", json!({"title": title, "author": "著者"}));
        assert_eq!(s, 201);
        v["id"].as_i64().unwrap()
    }
    fn count(&self) -> usize {
        self.call("GET", "/api/books", Value::Null).1.as_array().unwrap().len()
    }
}

// AC-0001-01
#[test]
fn ac_0001_01_register_without_isbn() {
    let t = T::new();
    let (s, v) = t.call("POST", "/api/books", json!({"title": "吾輩は猫である", "author": "夏目漱石"}));
    assert_eq!(s, 201);
    assert!(v["id"].is_i64());
    assert_eq!(v["title"], "吾輩は猫である");
    assert_eq!(v["author"], "夏目漱石");
    assert!(v["isbn"].is_null());
}

// AC-0001-02
#[test]
fn ac_0001_02_isbn10_normalized_to_13() {
    let t = T::new();
    let (s, v) = t.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": "0-306-40615-2"}));
    assert_eq!(s, 201);
    assert_eq!(v["isbn"], "9780306406157");
}

// AC-0001-03
#[test]
fn ac_0001_03_bad_isbn_rejected() {
    let t = T::new();
    for isbn in ["9780306406158", "12345"] {
        let (s, _) = t.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": isbn}));
        assert_eq!(s, 400, "{isbn}");
    }
    assert_eq!(t.count(), 0);
}

// AC-0001-04
#[test]
fn ac_0001_04_missing_title_or_author_rejected() {
    let t = T::new();
    let bodies = [
        json!({"author": "b"}),
        json!({"title": "   ", "author": "b"}),
        json!({"title": "a"}),
        json!({"title": "a", "author": ""}),
    ];
    for b in bodies {
        assert_eq!(t.call("POST", "/api/books", b.clone()).0, 400, "{b}");
    }
    assert_eq!(t.raw("POST", "/api/books", "").0, 400);
    assert_eq!(t.raw("POST", "/api/books", "{壊れた").0, 400);
    assert_eq!(t.count(), 0);
}

// AC-0001-05
#[test]
fn ac_0001_05_duplicate_isbn_10_vs_13() {
    let t = T::new();
    let (s0, _) = t.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": "9780306406157"}));
    assert_eq!(s0, 201);
    let (s, _) = t.call("POST", "/api/books", json!({"title": "c", "author": "d", "isbn": "0306406152"}));
    assert_eq!(s, 409);
    assert_eq!(t.count(), 1);
}

// AC-0001-15
#[test]
fn ac_0001_15_duplicate_isbn_13_vs_10() {
    let t = T::new();
    let (s0, _) = t.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": "0306406152"}));
    assert_eq!(s0, 201);
    let (s, _) = t.call("POST", "/api/books", json!({"title": "c", "author": "d", "isbn": "9780306406157"}));
    assert_eq!(s, 409);
    assert_eq!(t.count(), 1);
}

// AC-0001-06
#[test]
fn ac_0001_06_books_without_isbn_may_repeat() {
    let t = T::new();
    for _ in 0..2 {
        let (s, _) = t.call("POST", "/api/books", json!({"title": "日記", "author": "私"}));
        assert_eq!(s, 201);
    }
    assert_eq!(t.count(), 2);
}

// AC-0001-07
#[test]
fn ac_0001_07_list_in_registration_order() {
    let t = T::new();
    let a = t.add("A");
    let b = t.add("B");
    let (s, v) = t.call("GET", "/api/books", Value::Null);
    assert_eq!(s, 200);
    let ids: Vec<i64> = v.as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, vec![a, b]);
}

// AC-0001-16
#[test]
fn ac_0001_16_empty_list() {
    let t = T::new();
    let (s, v) = t.call("GET", "/api/books", Value::Null);
    assert_eq!(s, 200);
    assert_eq!(v, json!([]));
}

// AC-0001-08
#[test]
fn ac_0001_08_get_one_book_and_404() {
    let t = T::new();
    let id = t.add("A");
    let (s, v) = t.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    assert_eq!(v["title"], "A");
    assert_eq!(v["purchases"], json!([]));
    assert_eq!(v["readings"], json!([]));
    assert_eq!(t.call("GET", "/api/books/9999", Value::Null).0, 404);
}

// AC-0001-09
#[test]
fn ac_0001_09_delete_book_without_records() {
    let t = T::new();
    let id = t.add("A");
    let (s, body) = t.raw("DELETE", &format!("/api/books/{id}"), "");
    assert_eq!(s, 204);
    assert_eq!(body, "");
    assert_eq!(t.call("GET", &format!("/api/books/{id}"), Value::Null).0, 404);
}

// AC-0001-10
#[test]
fn ac_0001_10_delete_book_with_records_conflicts() {
    let t = T::new();
    let with_purchase = t.add("P");
    let with_reading = t.add("R");
    let conn = rusqlite::Connection::open(&t.path).unwrap();
    conn.execute(
        "INSERT INTO purchases (book_id, date, place, price) VALUES (?1, '2026-01-01', '店', 100)",
        [with_purchase],
    )
    .unwrap();
    conn.execute("INSERT INTO readings (book_id, started, finished) VALUES (?1, '2026-01-01', NULL)", [with_reading])
        .unwrap();
    for id in [with_purchase, with_reading] {
        assert_eq!(t.raw("DELETE", &format!("/api/books/{id}"), "").0, 409);
        assert_eq!(t.call("GET", &format!("/api/books/{id}"), Value::Null).0, 200);
    }
    let count = |table: &str| -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    };
    assert_eq!(count("purchases"), 1);
    assert_eq!(count("readings"), 1);
    assert_eq!(t.count(), 2);
}

// AC-0001-11
#[test]
fn ac_0001_11_delete_unknown_book() {
    let t = T::new();
    assert_eq!(t.raw("DELETE", "/api/books/9999", "").0, 404);
}

// AC-0001-13
#[test]
fn ac_0001_13_isbn_variants() {
    let cases = [
        (json!("080442957X"), json!("9780804429573")),
        (json!("9780804429573"), json!("9780804429573")),
        (Value::Null, Value::Null),
        (json!(""), Value::Null),
    ];
    for (i, (input, expected)) in cases.into_iter().enumerate() {
        let t = T::new();
        let (s, v) = t.call("POST", "/api/books", json!({"title": "t", "author": "b", "isbn": input}));
        assert_eq!(s, 201, "{i}");
        assert_eq!(v["isbn"], expected, "{i}");
    }
}

// AC-0001-14
#[test]
fn ac_0001_14_isbn13_979_prefix() {
    let t = T::new();
    let (s, v) = t.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": "9791000000008"}));
    assert_eq!(s, 201);
    assert_eq!(v["isbn"], "9791000000008");
}
