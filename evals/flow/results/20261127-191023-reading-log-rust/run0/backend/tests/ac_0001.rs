//! FEAT-0001 本の登録・一覧・詳細・削除（API の受入基準）
use readinglog::acceptance::Handler;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

struct Fx {
    h: Handler,
    path: PathBuf,
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn fx() -> Fx {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("readinglog-ac0001-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&path);
    Fx { h: Handler::new(&path).unwrap(), path }
}

impl Fx {
    fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let b = if body.is_null() { String::new() } else { body.to_string() };
        let (s, t) = self.h.handle(method, path, &b);
        let v = if t.is_empty() { Value::Null } else { serde_json::from_str(&t).unwrap() };
        (s, v)
    }
    fn post_book(&self, title: &str, author: &str, isbn: Option<&str>) -> (u16, Value) {
        let mut b = json!({"title": title, "author": author});
        if let Some(i) = isbn {
            b["isbn"] = json!(i);
        }
        self.call("POST", "/api/books", b)
    }
    fn book(&self) -> i64 {
        self.post_book("本", "著者", None).1["id"].as_i64().unwrap()
    }
    fn sql(&self) -> Connection {
        Connection::open(&self.path).unwrap()
    }
    fn count_books(&self) -> usize {
        self.call("GET", "/api/books", Value::Null).1.as_array().unwrap().len()
    }
}

// AC-0001-01
#[test]
fn ac_0001_01_register_without_isbn() {
    let f = fx();
    let (s, b) = f.post_book("吾輩は猫である", "夏目漱石", None);
    assert_eq!(s, 201);
    assert!(b["id"].is_i64());
    assert_eq!(b["title"], "吾輩は猫である");
    assert_eq!(b["author"], "夏目漱石");
    assert!(b["isbn"].is_null());
    let (s, l) = f.call("GET", "/api/books", Value::Null);
    assert_eq!(s, 200);
    assert_eq!(l.as_array().unwrap().len(), 1);
    assert_eq!(l[0], b);
    assert_eq!(l[0]["title"], "吾輩は猫である");
    assert!(l[0]["isbn"].is_null());
}

// AC-0001-02
#[test]
fn ac_0001_02_isbn10_with_hyphens_becomes_13() {
    let (s, b) = fx().post_book("a", "b", Some("0-306-40615-2"));
    assert_eq!(s, 201);
    assert_eq!(b["isbn"], "9780306406157");
}

// AC-0001-03
#[test]
fn ac_0001_03_isbn13_with_hyphens() {
    let (s, b) = fx().post_book("a", "b", Some("978-0-306-40615-7"));
    assert_eq!(s, 201);
    assert_eq!(b["isbn"], "9780306406157");
}

// AC-0001-04
#[test]
fn ac_0001_04_list_in_registration_order() {
    let f = fx();
    f.post_book("A", "B", None);
    f.post_book("C", "D", None);
    let (s, l) = f.call("GET", "/api/books", Value::Null);
    assert_eq!(s, 200);
    assert_eq!(l.as_array().unwrap().len(), 2);
    assert_eq!(l[0]["title"], "A");
    assert_eq!(l[1]["title"], "C");
}

// AC-0001-05
#[test]
fn ac_0001_05_invalid_title_or_author() {
    let f = fx();
    let long = "あ".repeat(201);
    let cases = [
        (json!({"author": "著"}), "題名を入力してください"),
        (json!({"title": "  ", "author": "著"}), "題名を入力してください"),
        (json!({"title": "題"}), "著者を入力してください"),
        (json!({"title": "題", "author": "　 "}), "著者を入力してください"),
        (json!({"title": long, "author": "著"}), "題名は 200 字までで入力してください"),
        (json!({"title": "題", "author": long}), "著者は 200 字までで入力してください"),
    ];
    for (body, msg) in cases {
        let (s, v) = f.call("POST", "/api/books", body);
        assert_eq!(s, 400);
        assert_eq!(v["error"], msg);
    }
    assert_eq!(f.count_books(), 0);
    let ok = "あ".repeat(200);
    assert_eq!(f.post_book(&ok, &ok, None).0, 201);
}

// AC-0001-06
#[test]
fn ac_0001_06_invalid_isbn() {
    let f = fx();
    for isbn in ["9780306406158", "0306406153"] {
        let (s, v) = f.post_book("a", "b", Some(isbn));
        assert_eq!(s, 400);
        assert_eq!(v["error"], "ISBN の検査用の数字が合いません");
    }
    for isbn in ["97803064061", "abc"] {
        let (s, v) = f.post_book("a", "b", Some(isbn));
        assert_eq!(s, 400);
        assert_eq!(v["error"], "ISBN は 10 桁か 13 桁で入力してください");
    }
    assert_eq!(f.count_books(), 0);
    // 文字列でない ISBN は形式の誤り
    for bad in [json!(9780306406157u64), json!(true), json!(["x"])] {
        let (s, v) = f.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": bad}));
        assert_eq!(s, 400);
        assert_eq!(v["error"], "ISBN は 10 桁か 13 桁で入力してください");
    }
    assert_eq!(f.count_books(), 0);
    let (s, v) = f.call("POST", "/api/books", json!({"title": "a", "author": "b", "isbn": null}));
    assert_eq!(s, 201);
    assert!(v["isbn"].is_null());
    f.call("DELETE", "/api/books/1", Value::Null);
    for blank in ["", "  "] {
        let (s, v) = f.post_book("a", "b", Some(blank));
        assert_eq!(s, 201);
        assert!(v["isbn"].is_null());
    }
}

// AC-0001-07
#[test]
fn ac_0001_07_isbn10_ending_in_x() {
    let (s, b) = fx().post_book("a", "b", Some("080442957X"));
    assert_eq!(s, 201);
    assert_eq!(b["isbn"], "9780804429573");
}

// AC-0001-08
#[test]
fn ac_0001_08_duplicate_isbn_after_normalizing() {
    let f = fx();
    assert_eq!(f.post_book("a", "b", Some("9780306406157")).0, 201);
    let (s, _) = f.post_book("別", "別", Some("0306406152"));
    assert_eq!(s, 409);
    assert_eq!(f.count_books(), 1);
}

// AC-0001-09
#[test]
fn ac_0001_09_books_without_isbn_may_duplicate() {
    let f = fx();
    assert_eq!(f.post_book("同じ", "同じ", None).0, 201);
    assert_eq!(f.post_book("同じ", "同じ", None).0, 201);
    assert_eq!(f.count_books(), 2);
}

// AC-0001-10
#[test]
fn ac_0001_10_purchases_oldest_first() {
    let f = fx();
    let id = f.book();
    let c = f.sql();
    for d in ["2026-03-05", "2026-01-10"] {
        c.execute("INSERT INTO purchases (book_id, date, place, price) VALUES (?1, ?2, NULL, 100)", params![id, d]).unwrap();
    }
    let (s, b) = f.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    assert!(b["readings"].is_array());
    assert_eq!(b["purchases"][0]["date"], "2026-01-10");
    assert_eq!(b["purchases"][1]["date"], "2026-03-05");
}

// AC-0001-11
#[test]
fn ac_0001_11_readings_oldest_first_with_notes() {
    let f = fx();
    let id = f.book();
    let c = f.sql();
    c.execute("INSERT INTO readings (book_id, started, finished) VALUES (?1, '2026-05-01', '2026-05-02')", params![id]).unwrap();
    c.execute("INSERT INTO readings (book_id, started, finished) VALUES (?1, '2026-02-01', '2026-02-02')", params![id]).unwrap();
    let early = c.last_insert_rowid();
    for t in ["甲", "乙"] {
        c.execute("INSERT INTO notes (reading_id, text) VALUES (?1, ?2)", params![early, t]).unwrap();
    }
    let (_, b) = f.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(b["readings"][0]["started"], "2026-02-01");
    assert_eq!(b["readings"][1]["started"], "2026-05-01");
    assert_eq!(b["readings"][0]["notes"][0]["text"], "甲");
    assert_eq!(b["readings"][0]["notes"][1]["text"], "乙");
    assert_eq!(b["readings"][1]["notes"].as_array().unwrap().len(), 0);
}

// AC-0001-12
#[test]
fn ac_0001_12_unknown_book_is_404() {
    assert_eq!(fx().call("GET", "/api/books/999", Value::Null).0, 404);
}

// AC-0001-13
#[test]
fn ac_0001_13_delete_book_without_records() {
    let f = fx();
    let id = f.book();
    let (s, v) = f.call("DELETE", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 204);
    assert!(v.is_null());
    assert_eq!(f.call("GET", &format!("/api/books/{id}"), Value::Null).0, 404);
}

// AC-0001-14
#[test]
fn ac_0001_14_cannot_delete_book_with_purchase() {
    let f = fx();
    let id = f.book();
    f.sql().execute("INSERT INTO purchases (book_id, date, place, price) VALUES (?1, '2026-01-01', NULL, 0)", params![id]).unwrap();
    assert_eq!(f.call("DELETE", &format!("/api/books/{id}"), Value::Null).0, 409);
    let (s, b) = f.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    assert_eq!(b["purchases"].as_array().unwrap().len(), 1);
}

// AC-0001-15
#[test]
fn ac_0001_15_cannot_delete_book_with_reading() {
    let f = fx();
    let id = f.book();
    let c = f.sql();
    c.execute("INSERT INTO readings (book_id, started) VALUES (?1, '2026-01-01')", params![id]).unwrap();
    let rid = c.last_insert_rowid();
    c.execute("INSERT INTO notes (reading_id, text) VALUES (?1, 'x')", params![rid]).unwrap();
    assert_eq!(f.call("DELETE", &format!("/api/books/{id}"), Value::Null).0, 409);
    let (_, b) = f.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(b["readings"][0]["notes"].as_array().unwrap().len(), 1);
    assert_eq!(b["readings"].as_array().unwrap().len(), 1);
    assert_eq!(b["title"], "本");
}

// AC-0001-16
#[test]
fn ac_0001_16_delete_unknown_book_is_404() {
    assert_eq!(fx().call("DELETE", "/api/books/999", Value::Null).0, 404);
}

// AC-0001-23
#[test]
fn ac_0001_23_book_fields_cannot_be_changed() {
    let f = fx();
    let (_, b) = f.post_book("題", "著", Some("9780306406157"));
    let id = b["id"].as_i64().unwrap();
    for m in ["PUT", "PATCH"] {
        let (s, _) = f.call(m, &format!("/api/books/{id}"), json!({"title": "変更"}));
        assert_eq!(s, 404);
    }
    let (_, now) = f.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(now["title"], "題");
    assert_eq!(now["author"], "著");
    assert_eq!(now["isbn"], "9780306406157");
}

// FEAT-0001 の詳細（AI が決めたこと）：前後の空白は取り除いて保存する。文字の数はコードポイント。
// AC-0001-05 AC-0001-06
#[test]
fn ac_0001_05_06_trim_and_count_characters() {
    let f = fx();
    let (s, b) = f.post_book("  題  ", " 著 ", Some(" 978-0-306-40615-7 "));
    assert_eq!(s, 201);
    assert_eq!(b["title"], "題");
    assert_eq!(b["author"], "著");
    assert_eq!(b["isbn"], "9780306406157");
    let padded = format!(" {} ", "あ".repeat(200));
    assert_eq!(f.post_book(&padded, "著", None).0, 201);
    // 200 字は 600 バイトを超えるが、字の数で数えるので通る。201 字は通らない。
    assert_eq!(f.post_book(&"あ".repeat(201), "著", None).0, 400);
}

// AC-0001-10 AC-0001-11（同じ日は id の小さい順）
#[test]
fn ac_0001_10_11_same_day_ordered_by_id() {
    let f = fx();
    let id = f.book();
    let c = f.sql();
    for p in [100, 200] {
        c.execute("INSERT INTO purchases (book_id, date, place, price) VALUES (?1, '2026-03-05', NULL, ?2)", params![id, p]).unwrap();
    }
    for _ in 0..2 {
        c.execute("INSERT INTO readings (book_id, started, finished) VALUES (?1, '2026-04-01', '2026-04-02')", params![id]).unwrap();
    }
    let (_, b) = f.call("GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(b["purchases"][0]["price"], 100);
    assert_eq!(b["purchases"][1]["price"], 200);
    assert!(b["readings"][0]["id"].as_i64().unwrap() < b["readings"][1]["id"].as_i64().unwrap());
}
