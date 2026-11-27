//! FEAT-0004 年ごとの集計（API の受入基準）
use readinglog::acceptance::Handler;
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

/// 今日（日本時間）を 2027-01-01 に固定した入口（2026 年の日付をすべて過去にするため）
fn fx() -> Fx {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("readinglog-ac0004-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&path);
    Fx { h: Handler::with_fixed_today(&path, "2027-01-01").unwrap(), path }
}

impl Fx {
    fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let b = if body.is_null() { String::new() } else { body.to_string() };
        let (s, t) = self.h.handle(method, path, &b);
        (s, if t.is_empty() { Value::Null } else { serde_json::from_str(&t).unwrap() })
    }
    fn book(&self) -> i64 {
        self.call("POST", "/api/books", json!({"title": "本", "author": "著者"})).1["id"].as_i64().unwrap()
    }
    fn buy(&self, book: i64, date: &str, price: i64) {
        assert_eq!(self.call("POST", &format!("/api/books/{book}/purchases"), json!({"date": date, "price": price})).0, 201);
    }
    fn read(&self, book: i64, started: &str, finished: Option<&str>) -> i64 {
        let mut b = json!({"started": started});
        if let Some(f) = finished {
            b["finished"] = json!(f);
        }
        let (s, r) = self.call("POST", &format!("/api/books/{book}/readings"), b);
        assert_eq!(s, 201);
        r["id"].as_i64().unwrap()
    }
    fn stats(&self, year: i32) -> Value {
        let (s, v) = self.call("GET", &format!("/api/stats/yearly?year={year}"), Value::Null);
        assert_eq!(s, 200);
        v
    }
}

// AC-0004-01
#[test]
fn ac_0004_01_spent_counts_purchases_by_purchase_date() {
    let f = fx();
    let (b, c) = (f.book(), f.book());
    f.buy(b, "2026-03-05", 1500);
    f.buy(c, "2026-12-31", 800);
    f.buy(c, "2025-12-31", 300);
    let v = f.stats(2026);
    assert_eq!(v["year"], 2026);
    assert_eq!(v["spent"], 2300);
    assert_eq!(f.stats(2025)["spent"], 300);
}

// AC-0004-02
#[test]
fn ac_0004_02_finished_counts_by_finished_date() {
    let f = fx();
    let (a, b, c) = (f.book(), f.book(), f.book());
    f.read(a, "2026-02-01", Some("2026-02-20"));
    f.read(b, "2026-12-01", Some("2026-12-31"));
    f.read(c, "2025-12-01", Some("2025-12-31"));
    let v = f.stats(2026);
    assert_eq!(v["readings_finished"], 2);
    assert_eq!(v["books_finished"], 2);
    let v = f.stats(2025);
    assert_eq!(v["readings_finished"], 1);
    assert_eq!(v["books_finished"], 1);
}

// AC-0004-03
#[test]
fn ac_0004_03_same_book_finished_twice_is_one_book() {
    let f = fx();
    let b = f.book();
    f.read(b, "2026-02-01", Some("2026-02-20"));
    f.read(b, "2026-09-01", Some("2026-09-30"));
    let v = f.stats(2026);
    assert_eq!(v["readings_finished"], 2);
    assert_eq!(v["books_finished"], 1);
}

// AC-0004-04
#[test]
fn ac_0004_04_in_progress_is_not_counted() {
    let f = fx();
    let b = f.book();
    let r = f.read(b, "2026-03-01", None);
    let v = f.stats(2026);
    assert_eq!(v["readings_finished"], 0);
    assert_eq!(v["books_finished"], 0);
    let (s, _) = f.call("PATCH", &format!("/api/readings/{r}"), json!({"finished": "2026-03-10"}));
    assert_eq!(s, 200);
    let v = f.stats(2026);
    assert_eq!(v["readings_finished"], 1);
    assert_eq!(v["books_finished"], 1);
}

// AC-0004-05
#[test]
fn ac_0004_05_reading_across_years_counts_in_finished_year() {
    let f = fx();
    let b = f.book();
    f.read(b, "2025-12-20", Some("2026-01-05"));
    let y25 = f.stats(2025);
    assert_eq!(y25["readings_finished"], 0);
    assert_eq!(y25["books_finished"], 0);
    let y26 = f.stats(2026);
    assert_eq!(y26["readings_finished"], 1);
    assert_eq!(y26["books_finished"], 1);
}

// AC-0004-06
#[test]
fn ac_0004_06_year_without_records_is_all_zero() {
    let v = fx().stats(2026);
    assert_eq!(v, json!({"year": 2026, "books_finished": 0, "readings_finished": 0, "spent": 0}));
}

// AC-0004-07
#[test]
fn ac_0004_07_invalid_year() {
    let f = fx();
    let msg = "年は 1000 から 9999 の整数で入力してください";
    for q in [
        "/api/stats/yearly",
        "/api/stats/yearly?year=",
        "/api/stats/yearly?year=abc",
        "/api/stats/yearly?year=2026.5",
        "/api/stats/yearly?year=999",
        "/api/stats/yearly?year=10000",
        "/api/stats/yearly?year=-2026",
        "/api/stats/yearly?year=%2B2026",
        "/api/stats/yearly?year=02026",
        "/api/stats/yearly?year=%32026",
        "/api/stats/yearly?other=2026",
    ] {
        let (s, v) = f.call("GET", q, Value::Null);
        assert_eq!(s, 400, "{q}");
        assert_eq!(v["error"], msg, "{q}");
    }
    assert_eq!(f.call("GET", "/api/stats/yearly?year=1000", Value::Null).0, 200);
    assert_eq!(f.call("GET", "/api/stats/yearly?year=9999", Value::Null).0, 200);
    // 他の問い合わせが付いていても、year があれば読める
    assert_eq!(f.call("GET", "/api/stats/yearly?x=1&year=2026", Value::Null).0, 200);
}
