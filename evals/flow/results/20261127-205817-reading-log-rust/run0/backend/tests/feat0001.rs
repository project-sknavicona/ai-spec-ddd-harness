//! FEAT-0001 本の登録・一覧・削除（API の部分）。画面の受入基準は frontend/tests にある。

use readinglog::acceptance::Handler;
use serde_json::Value;

fn handler() -> (Handler, tempfile_dir::Dir) {
    let dir = tempfile_dir::Dir::new();
    let h = Handler::new(&dir.path().join("t.sqlite")).unwrap();
    (h, dir)
}

mod tempfile_dir {
    use std::path::{Path, PathBuf};
    pub struct Dir(PathBuf);
    impl Dir {
        pub fn new() -> Dir {
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("readinglog-test-{}-{}-{}", std::process::id(), n, seq));
            std::fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
        pub fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn post_book(h: &Handler, title: &str, author: &str, isbn: Option<&str>) -> (u16, Value) {
    let mut body = serde_json::json!({ "title": title, "author": author });
    if let Some(i) = isbn {
        body["isbn"] = Value::String(i.to_string());
    }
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
fn ac_0001_01_register_without_isbn() {
    let (h, _d) = handler();
    let (s, b) = post_book(&h, "吾輩は猫である", "夏目漱石", None);
    assert_eq!(s, 201);
    assert_eq!(b["title"], "吾輩は猫である");
    assert_eq!(b["author"], "夏目漱石");
    assert!(b["isbn"].is_null());
    assert!(b["id"].is_i64());
    assert_eq!(list(&h).len(), 1);
}

// AC-0001-02
#[test]
fn ac_0001_02_empty_title_is_rejected() {
    let (h, _d) = handler();
    for t in ["", "   ", "　"] {
        let (s, b) = post_book(&h, t, "夏目漱石", None);
        assert_eq!(s, 400);
        assert_eq!(b["error"], "題名を入力してください");
    }
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-03
#[test]
fn ac_0001_03_empty_author_is_rejected() {
    let (h, _d) = handler();
    for a in ["", "  "] {
        let (s, b) = post_book(&h, "吾輩は猫である", a, None);
        assert_eq!(s, 400);
        assert_eq!(b["error"], "著者を入力してください");
    }
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-04
#[test]
fn ac_0001_04_list_is_in_id_order() {
    let (h, _d) = handler();
    for t in ["い", "ろ", "は"] {
        post_book(&h, t, "著者", None);
    }
    let books = list(&h);
    let ids: Vec<i64> = books.iter().map(|b| b["id"].as_i64().unwrap()).collect();
    assert_eq!(books.len(), 3);
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
    let titles: Vec<&str> = books.iter().map(|b| b["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["い", "ろ", "は"]);
}

// AC-0001-05
#[test]
fn ac_0001_05_isbn10_becomes_isbn13() {
    let (h, _d) = handler();
    let (s, b) = post_book(&h, "本", "著", Some("4-00-310101-4"));
    assert_eq!(s, 201);
    assert_eq!(b["isbn"], "9784003101018");
}

// AC-0001-06
#[test]
fn ac_0001_06_isbn10_ending_with_x() {
    let (h, _d) = handler();
    for i in ["400310109X", "400310109x"] {
        let (s, b) = post_book(&h, "本", "著", Some(i));
        assert_eq!(s, 201);
        assert_eq!(b["isbn"], "9784003101094");
    }
}

// AC-0001-07
#[test]
fn ac_0001_07_bad_isbn10_check_digit() {
    let (h, _d) = handler();
    let (s, b) = post_book(&h, "本", "著", Some("4003101015"));
    assert_eq!(s, 400);
    assert_eq!(b["error"], "ISBN のチェックディジットが合いません");
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-08
#[test]
fn ac_0001_08_bad_isbn13_check_digit() {
    let (h, _d) = handler();
    let (s, b) = post_book(&h, "本", "著", Some("9784003101019"));
    assert_eq!(s, 400);
    assert_eq!(b["error"], "ISBN のチェックディジットが合いません");
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-09
#[test]
fn ac_0001_09_bad_isbn_shape() {
    let (h, _d) = handler();
    for i in ["12345", "97840031010ab", "９７８４００３１０１０１８"] {
        let (s, b) = post_book(&h, "本", "著", Some(i));
        assert_eq!(s, 400, "{}", i);
        assert_eq!(b["error"], "ISBN は 10 桁か 13 桁の数字で入力してください");
    }
    assert_eq!(list(&h).len(), 0);
}

// AC-0001-10
#[test]
fn ac_0001_10_blank_isbn_means_none() {
    let (h, _d) = handler();
    for i in ["", "   "] {
        let (s, b) = post_book(&h, "本", "著", Some(i));
        assert_eq!(s, 201);
        assert!(b["isbn"].is_null());
    }
}

// AC-0001-11
#[test]
fn ac_0001_11_same_isbn_twice_is_allowed() {
    let (h, _d) = handler();
    assert_eq!(post_book(&h, "本", "著", Some("9784003101018")).0, 201);
    assert_eq!(post_book(&h, "本", "著", Some("4-00-310101-4")).0, 201);
    let books = list(&h);
    assert_eq!(books.len(), 2);
    assert_eq!(books[0]["isbn"], books[1]["isbn"]);
}

// AC-0001-12
#[test]
fn ac_0001_12_delete_book_without_records() {
    let (h, _d) = handler();
    let id = post_book(&h, "本", "著", None).1["id"].as_i64().unwrap();
    let (s, b) = h.handle("DELETE", &format!("/api/books/{}", id), "");
    assert_eq!((s, b.as_str()), (204, ""));
    assert_eq!(list(&h).len(), 0);
}

// 買った記録・読んだ記録は FEAT-0002 の API で作る。この機能の検査では、表へ直接入れる。
fn insert_record(dir: &tempfile_dir::Dir, sql: &str) {
    let c = rusqlite::Connection::open(dir.path().join("t.sqlite")).unwrap();
    c.execute_batch(sql).unwrap();
}

// AC-0001-13
#[test]
fn ac_0001_13_book_with_purchase_cannot_be_deleted() {
    let (h, d) = handler();
    let id = post_book(&h, "本", "著", None).1["id"].as_i64().unwrap();
    insert_record(&d, &format!("INSERT INTO purchases (book_id, date, place, price) VALUES ({}, '2026-03-01', '店', 100)", id));
    let (s, b) = h.handle("DELETE", &format!("/api/books/{}", id), "");
    assert_eq!(s, 409);
    let v: Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["error"], "買った記録か読んだ記録がある本は消せません");
    assert_eq!(list(&h).len(), 1);
}

// AC-0001-14
#[test]
fn ac_0001_14_book_with_reading_cannot_be_deleted() {
    let (h, d) = handler();
    let id = post_book(&h, "本", "著", None).1["id"].as_i64().unwrap();
    insert_record(&d, &format!("INSERT INTO readings (book_id, started) VALUES ({}, '2026-04-01')", id));
    let (s, _) = h.handle("DELETE", &format!("/api/books/{}", id), "");
    assert_eq!(s, 409);
    assert_eq!(list(&h).len(), 1);
}

// AC-0001-15
#[test]
fn ac_0001_15_missing_book_is_404() {
    let (h, _d) = handler();
    assert_eq!(h.handle("DELETE", "/api/books/999", "").0, 404);
    assert_eq!(h.handle("GET", "/api/books/999", "").0, 404);
}
