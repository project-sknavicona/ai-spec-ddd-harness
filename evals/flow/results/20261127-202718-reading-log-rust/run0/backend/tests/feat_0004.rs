//! FEAT-0004 年ごとの集計（API の受入基準）
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn handler() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p: PathBuf = std::env::temp_dir().join(format!("readinglog-feat0004-{}-{}.sqlite3", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn json_of(r: (u16, String)) -> (u16, Value) {
    (r.0, serde_json::from_str(&r.1).unwrap_or(Value::Null))
}

fn book(h: &Handler, title: &str) -> i64 {
    json_of(h.handle("POST", "/api/books", &json!({"title": title, "author": "a"}).to_string())).1["id"].as_i64().unwrap()
}

fn read(h: &Handler, book: i64, started: &str, finished: Option<&str>) {
    let (s, _) = json_of(h.handle(
        "POST",
        &format!("/api/books/{book}/readings"),
        &json!({"started": started, "finished": finished}).to_string(),
    ));
    assert_eq!(s, 201);
}

fn buy(h: &Handler, book: i64, date: &str, price: i64) {
    let (s, _) = json_of(h.handle(
        "POST",
        &format!("/api/books/{book}/purchases"),
        &json!({"date": date, "place": "p", "price": price}).to_string(),
    ));
    assert_eq!(s, 201);
}

fn stats(h: &Handler, year: i32) -> Value {
    let (s, v) = json_of(h.handle("GET", &format!("/api/stats/yearly?year={year}"), ""));
    assert_eq!(s, 200);
    v
}

// AC-0004-01
#[test]
fn ac_0004_01_counts_readings_and_books_finished_in_the_year() {
    let h = handler();
    let a = book(&h, "a");
    let b = book(&h, "b");
    let c = book(&h, "c");
    read(&h, a, "2026-01-01", Some("2026-01-10"));
    read(&h, a, "2026-06-20", Some("2026-07-01"));
    read(&h, b, "2026-03-01", Some("2026-03-05"));
    read(&h, c, "2025-12-20", Some("2025-12-31"));
    let v = stats(&h, 2026);
    assert_eq!(v["year"], 2026);
    assert_eq!(v["readings_finished"], 3);
    assert_eq!(v["books_finished"], 2);
    let v = stats(&h, 2025);
    assert_eq!((v["readings_finished"].as_i64(), v["books_finished"].as_i64()), (Some(1), Some(1)));
}

// AC-0004-02
#[test]
fn ac_0004_02_readings_in_progress_are_not_counted() {
    let h = handler();
    let a = book(&h, "a");
    let b = book(&h, "b");
    read(&h, a, "2026-02-01", None);
    read(&h, b, "2026-02-01", Some("2026-02-03"));
    read(&h, b, "2026-03-01", None);
    let v = stats(&h, 2026);
    assert_eq!((v["readings_finished"].as_i64(), v["books_finished"].as_i64()), (Some(1), Some(1)));
}

// AC-0004-03
#[test]
fn ac_0004_03_spent_is_the_sum_of_purchases_in_the_year() {
    let h = handler();
    let a = book(&h, "a");
    buy(&h, a, "2026-02-01", 1500);
    buy(&h, a, "2026-12-31", 800);
    buy(&h, a, "2025-12-31", 3000);
    buy(&h, a, "2027-01-01", 500);
    read(&h, a, "2026-05-01", None);
    assert_eq!(stats(&h, 2026)["spent"], 2300);
    assert_eq!(stats(&h, 2025)["spent"], 3000);
    assert_eq!(stats(&h, 2027)["spent"], 500);
}

// AC-0004-04
#[test]
fn ac_0004_04_empty_year_is_all_zero() {
    let h = handler();
    let v = stats(&h, 2026);
    assert_eq!(v, json!({"year": 2026, "books_finished": 0, "readings_finished": 0, "spent": 0}));
}

// AC-0004-05
#[test]
fn ac_0004_05_invalid_year_is_rejected() {
    let h = handler();
    for q in [
        "/api/stats/yearly",
        "/api/stats/yearly?year=",
        "/api/stats/yearly?year=abc",
        "/api/stats/yearly?year=2026.5",
        "/api/stats/yearly?year=0",
        "/api/stats/yearly?year=-1",
        "/api/stats/yearly?year=10000",
        "/api/stats/yearly?other=2026",
    ] {
        let (s, v) = json_of(h.handle("GET", q, ""));
        assert_eq!(s, 400, "{q}");
        assert!(v["error"].is_string());
    }
    assert_eq!(stats(&h, 1)["year"], 1);
    assert_eq!(stats(&h, 9999)["year"], 9999);
}

// detail の決めたこと：集計は GET だけ。先頭に 0 の付いた年（02026）は 2026 として読む
#[test]
fn detail_stats_method_and_leading_zero() {
    let h = handler();
    assert_eq!(h.handle("POST", "/api/stats/yearly?year=2026", "").0, 405);
    let (s, v) = json_of(h.handle("GET", "/api/stats/yearly?year=02026", ""));
    assert_eq!((s, v["year"].as_i64()), (200, Some(2026)));
}
