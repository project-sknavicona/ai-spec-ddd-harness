//! FEAT-0001：本の登録・一覧・取得・削除（API）の受入テスト。
use readinglog::acceptance::Handler;
use rusqlite::Connection;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn db_path() -> PathBuf {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f1-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    p
}

fn setup() -> (Handler, PathBuf) {
    let p = db_path();
    (Handler::new(&p).unwrap(), p)
}

fn post_book(h: &Handler, body: &str) -> (u16, Value) {
    let (s, b) = h.handle("POST", "/api/books", body);
    (
        s,
        if b.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&b).unwrap()
        },
    )
}

fn list(h: &Handler) -> Vec<Value> {
    let (s, b) = h.handle("GET", "/api/books", "");
    assert_eq!(s, 200);
    serde_json::from_str::<Vec<Value>>(&b).unwrap()
}

// AC-0001-01
#[test]
fn ac_0001_01_register_without_isbn() {
    let (h, _) = setup();
    let (s, b) = post_book(&h, r#"{"title":"リーダブルコード","author":"Boswell"}"#);
    assert_eq!(s, 201);
    assert!(b["id"].is_i64());
    assert_eq!(b["title"], "リーダブルコード");
    assert_eq!(b["author"], "Boswell");
    assert_eq!(b["isbn"], Value::Null);
    assert_eq!(list(&h).len(), 1);
}

// AC-0001-02
#[test]
fn ac_0001_02_isbn10_is_normalized_to_13() {
    let (h, _) = setup();
    let (s, b) = post_book(&h, r#"{"title":"T","author":"A","isbn":"4-7741-8411-X"}"#);
    assert_eq!(s, 201);
    assert_eq!(b["isbn"], "9784774184111");
}

// AC-0001-03
#[test]
fn ac_0001_03_isbn13_with_space() {
    let (h, _) = setup();
    let (s, b) = post_book(&h, r#"{"title":"T","author":"A","isbn":"978 4774184111"}"#);
    assert_eq!(s, 201);
    assert_eq!(b["isbn"], "9784774184111");
}

// AC-0001-04
#[test]
fn ac_0001_04_missing_title_or_author_is_400() {
    let (h, _) = setup();
    for body in [
        r#"{"title":"","author":"A"}"#,
        r#"{"title":"T","author":""}"#,
        r#"{"author":"A"}"#,
        r#"{"title":"  ","author":"A"}"#,
    ] {
        assert_eq!(post_book(&h, body).0, 400, "{}", body);
    }
    assert_eq!(h.handle("POST", "/api/books", "not json").0, 400);
    assert!(list(&h).is_empty());
}

// AC-0001-05
#[test]
fn ac_0001_05_invalid_isbn_is_400() {
    let (h, _) = setup();
    for isbn in ["9784774184112", "12345", "4774184110"] {
        let body = format!(r#"{{"title":"T","author":"A","isbn":"{}"}}"#, isbn);
        assert_eq!(post_book(&h, &body).0, 400, "{}", isbn);
    }
    assert!(list(&h).is_empty());
}

// AC-0001-06
#[test]
fn ac_0001_06_duplicate_isbn_is_409() {
    let (h, _) = setup();
    assert_eq!(
        post_book(&h, r#"{"title":"A","author":"X","isbn":"9784774184111"}"#).0,
        201
    );
    assert_eq!(
        post_book(&h, r#"{"title":"B","author":"Y","isbn":"4-7741-8411-X"}"#).0,
        409
    );
    assert_eq!(list(&h).len(), 1);
}

// AC-0001-07
#[test]
fn ac_0001_07_books_without_isbn_may_repeat() {
    let (h, _) = setup();
    assert_eq!(post_book(&h, r#"{"title":"A","author":"X"}"#).0, 201);
    assert_eq!(post_book(&h, r#"{"title":"A","author":"X"}"#).0, 201);
    assert_eq!(list(&h).len(), 2);
}

// AC-0001-08
#[test]
fn ac_0001_08_list_in_registration_order() {
    let (h, _) = setup();
    for t in ["A", "B", "C"] {
        post_book(&h, &format!(r#"{{"title":"{}","author":"X"}}"#, t));
    }
    let titles: Vec<String> = list(&h)
        .iter()
        .map(|b| b["title"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(titles, ["A", "B", "C"]);
}

fn seed(path: &PathBuf, sql: &str) {
    Connection::open(path).unwrap().execute_batch(sql).unwrap();
}

// AC-0001-09
#[test]
fn ac_0001_09_detail_orders_by_date() {
    let (h, p) = setup();
    let (_, b) = post_book(&h, r#"{"title":"A","author":"X"}"#);
    let id = b["id"].as_i64().unwrap();
    seed(&p, &format!(
        "INSERT INTO purchases(book_id,date,place,price) VALUES ({id},'2026-03-01','x',100),({id},'2026-01-15','y',200);
         INSERT INTO readings(book_id,started,finished) VALUES ({id},'2026-05-01','2026-05-09'),({id},'2026-02-01',NULL),({id},'2026-02-01','2026-02-03');
         INSERT INTO notes(reading_id,text) SELECT id,'学び' FROM readings WHERE started='2026-02-01' AND finished IS NULL;"));
    let (s, body) = h.handle("GET", &format!("/api/books/{id}"), "");
    assert_eq!(s, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    let pd: Vec<&str> = v["purchases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["date"].as_str().unwrap())
        .collect();
    assert_eq!(pd, ["2026-01-15", "2026-03-01"]);
    let rs = v["readings"].as_array().unwrap();
    assert_eq!(rs.len(), 3);
    // 同じ読み始めた日は、記録した順（id の小さい順）
    assert_eq!(rs[0]["started"], "2026-02-01");
    assert_eq!(rs[0]["finished"], Value::Null);
    assert_eq!(rs[1]["started"], "2026-02-01");
    assert_eq!(rs[1]["finished"], "2026-02-03");
    assert_eq!(rs[2]["started"], "2026-05-01");
    assert_eq!(rs[2]["finished"], "2026-05-09");
    assert_eq!(rs[0]["notes"].as_array().unwrap().len(), 1);
    assert_eq!(rs[0]["notes"][0]["text"], "学び");
    assert_eq!(rs[1]["notes"].as_array().unwrap().len(), 0);
}

// AC-0001-09（detail：同じ日付は記録した順）
#[test]
fn ac_0001_09_same_date_purchases_keep_registration_order() {
    let (h, p) = setup();
    let (_, b) = post_book(&h, r#"{"title":"A","author":"X"}"#);
    let id = b["id"].as_i64().unwrap();
    seed(&p, &format!(
        "INSERT INTO purchases(book_id,date,place,price) VALUES ({id},'2026-01-01','先',1),({id},'2026-01-01','後',2);"));
    let (_, body) = h.handle("GET", &format!("/api/books/{id}"), "");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["purchases"][0]["place"], "先");
    assert_eq!(v["purchases"][1]["place"], "後");
}

// AC-0001-10（detail：整数でない id は 404）
#[test]
fn ac_0001_10_non_integer_id_is_404() {
    let (h, _) = setup();
    for path in ["/api/books/abc", "/api/books/+5", "/api/books/1.5"] {
        assert_eq!(h.handle("GET", path, "").0, 404, "{}", path);
        assert_eq!(h.handle("DELETE", path, "").0, 404, "{}", path);
    }
}

// AC-0001-02（detail：isbn が空文字列なら ISBN なし。末尾は x でも X でもよい）
#[test]
fn ac_0001_02_empty_isbn_string_means_none_and_lowercase_x_is_accepted() {
    let (h, _) = setup();
    let (s, b) = post_book(&h, r#"{"title":"T","author":"A","isbn":"  "}"#);
    assert_eq!((s, &b["isbn"]), (201, &Value::Null));
    let (s, b) = post_book(&h, r#"{"title":"T","author":"A","isbn":"477418411x"}"#);
    assert_eq!((s, b["isbn"].as_str()), (201, Some("9784774184111")));
}

// AC-0001-10
#[test]
fn ac_0001_10_unknown_book_is_404() {
    let (h, _) = setup();
    assert_eq!(h.handle("GET", "/api/books/999", "").0, 404);
}

// AC-0001-11
#[test]
fn ac_0001_11_delete_book_without_records() {
    let (h, _) = setup();
    let (_, b) = post_book(&h, r#"{"title":"A","author":"X"}"#);
    let id = b["id"].as_i64().unwrap();
    let (s, body) = h.handle("DELETE", &format!("/api/books/{id}"), "");
    assert_eq!((s, body.as_str()), (204, ""));
    assert_eq!(h.handle("GET", &format!("/api/books/{id}"), "").0, 404);
}

// AC-0001-12
#[test]
fn ac_0001_12_book_with_records_cannot_be_deleted() {
    let (h, p) = setup();
    let (_, a) = post_book(&h, r#"{"title":"A","author":"X"}"#);
    let (_, b) = post_book(&h, r#"{"title":"B","author":"X"}"#);
    let (ia, ib) = (a["id"].as_i64().unwrap(), b["id"].as_i64().unwrap());
    seed(
        &p,
        &format!(
            "INSERT INTO purchases(book_id,date,place,price) VALUES ({ia},'2026-01-01','x',1);
         INSERT INTO readings(book_id,started,finished) VALUES ({ib},'2026-01-01',NULL);"
        ),
    );
    assert_eq!(h.handle("DELETE", &format!("/api/books/{ia}"), "").0, 409);
    assert_eq!(h.handle("DELETE", &format!("/api/books/{ib}"), "").0, 409);
    let get = |id: i64| -> Value {
        let (s, body) = h.handle("GET", &format!("/api/books/{id}"), "");
        assert_eq!(s, 200);
        serde_json::from_str(&body).unwrap()
    };
    assert_eq!(get(ia)["purchases"].as_array().unwrap().len(), 1);
    assert_eq!(get(ib)["readings"].as_array().unwrap().len(), 1);
}

// AC-0001-13
#[test]
fn ac_0001_13_delete_unknown_is_404() {
    let (h, _) = setup();
    assert_eq!(h.handle("DELETE", "/api/books/999", "").0, 404);
}
