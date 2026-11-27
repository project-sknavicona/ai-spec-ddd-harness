//! FEAT-0004 年ごとの集計 の受入テスト（入口の Handler を直接呼ぶ）。
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn handler() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f4-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn call(h: &Handler, m: &str, p: &str, body: Value) -> (u16, Value) {
    let b = if body.is_null() { String::new() } else { body.to_string() };
    let (s, out) = h.handle(m, p, &b);
    (s, if out.is_empty() { Value::Null } else { serde_json::from_str(&out).unwrap() })
}

fn add_book(h: &Handler, title: &str) -> i64 {
    let (s, v) = call(h, "POST", "/api/books", json!({"title": title, "author": "著者"}));
    assert_eq!(s, 201);
    v["id"].as_i64().unwrap()
}

fn buy(h: &Handler, book: i64, date: &str, price: i64) {
    let (s, _) = call(h, "POST", &format!("/api/books/{book}/purchases"), json!({"date": date, "place": "店", "price": price}));
    assert_eq!(s, 201);
}

fn read(h: &Handler, book: i64, started: &str, finished: Option<&str>) {
    let (s, _) = call(h, "POST", &format!("/api/books/{book}/readings"), json!({"started": started, "finished": finished}));
    assert_eq!(s, 201);
}

fn yearly(h: &Handler, year: i64) -> Value {
    let (s, v) = call(h, "GET", &format!("/api/stats/yearly?year={year}"), Value::Null);
    assert_eq!(s, 200);
    v
}

// AC-0004-01
#[test]
fn ac_0004_01_empty_year() {
    let h = handler();
    let (s, v) = call(&h, "GET", "/api/stats/yearly?year=2026", Value::Null);
    assert_eq!(s, 200);
    assert_eq!(v, json!({"year": 2026, "books_finished": 0, "readings_finished": 0, "spent": 0}));
}

// AC-0004-02
#[test]
fn ac_0004_02_spent_by_purchase_year() {
    let h = handler();
    let a = add_book(&h, "A");
    buy(&h, a, "2026-01-10", 1000);
    buy(&h, a, "2026-12-31", 250);
    buy(&h, a, "2025-12-31", 500);
    buy(&h, a, "2027-01-01", 300);
    assert_eq!(yearly(&h, 2026)["spent"], 1250);
}

// AC-0004-03
#[test]
fn ac_0004_03_readings_and_books_counted_separately() {
    let h = handler();
    let a = add_book(&h, "A");
    let b = add_book(&h, "B");
    read(&h, a, "2026-02-01", Some("2026-02-10"));
    read(&h, a, "2026-06-01", Some("2026-06-20"));
    read(&h, b, "2026-03-01", Some("2026-03-05"));
    let v = yearly(&h, 2026);
    assert_eq!(v["readings_finished"], 3);
    assert_eq!(v["books_finished"], 2);
}

// AC-0004-04
#[test]
fn ac_0004_04_counted_by_finish_year_and_unfinished_excluded() {
    let h = handler();
    let a = add_book(&h, "A");
    read(&h, a, "2025-12-20", Some("2026-01-05"));
    read(&h, a, "2026-02-01", None);
    let y26 = yearly(&h, 2026);
    assert_eq!((y26["readings_finished"].clone(), y26["books_finished"].clone()), (json!(1), json!(1)));
    let y25 = yearly(&h, 2025);
    assert_eq!((y25["readings_finished"].clone(), y25["books_finished"].clone()), (json!(0), json!(0)));
}

// AC-0004-05
#[test]
fn ac_0004_05_bad_year_rejected() {
    let h = handler();
    for q in ["", "?year=abc", "?year=0", "?year=-1", "?year=2026.5", "?year=2026abc", "?year=", "?year=10000"] {
        let (s, _) = call(&h, "GET", &format!("/api/stats/yearly{q}"), Value::Null);
        assert_eq!(s, 400, "{q}");
    }
}
