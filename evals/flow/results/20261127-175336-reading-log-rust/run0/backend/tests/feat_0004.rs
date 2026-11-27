//! FEAT-0004 年ごとの集計

use readinglog::acceptance::Handler;
use serde_json::{json, Value};

struct Env {
    handler: Handler,
    dir: std::path::PathBuf,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn env(name: &str) -> Env {
    let dir = std::env::temp_dir().join(format!("readinglog-f4-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let handler = Handler::new(&dir.join("test.db")).unwrap();
    Env { handler, dir }
}

fn call(e: &Env, method: &str, path: &str, body: Value) -> (u16, Value) {
    let b = if body.is_null() { String::new() } else { body.to_string() };
    let (status, text) = e.handler.handle(method, path, &b);
    let v = if text.is_empty() { Value::Null } else { serde_json::from_str(&text).unwrap() };
    (status, v)
}

fn book(e: &Env, title: &str) -> i64 {
    let (s, v) = call(e, "POST", "/api/books", json!({"title": title, "author": "A"}));
    assert_eq!(s, 201);
    v["id"].as_i64().unwrap()
}

fn read(e: &Env, book: i64, started: &str, finished: Value) {
    let (s, v) = call(e, "POST", &format!("/api/books/{book}/readings"), json!({"started": started, "finished": finished}));
    assert_eq!(s, 201, "{v}");
}

fn buy(e: &Env, book: i64, date: &str, price: i64) {
    let (s, v) = call(e, "POST", &format!("/api/books/{book}/purchases"), json!({"date": date, "place": "p", "price": price}));
    assert_eq!(s, 201, "{v}");
}

fn stats(e: &Env, year: &str) -> Value {
    let (s, v) = call(e, "GET", &format!("/api/stats/yearly?year={year}"), Value::Null);
    assert_eq!(s, 200, "{v}");
    v
}

// AC-0004-01
#[test]
fn ac_0004_01_books_and_readings_finished() {
    let e = env("01");
    let a = book(&e, "A");
    let b = book(&e, "B");
    let c = book(&e, "C");
    read(&e, a, "2026-01-01", json!("2026-02-01"));
    read(&e, a, "2026-08-01", json!("2026-09-01"));
    read(&e, b, "2026-12-01", json!("2026-12-31"));
    read(&e, a, "2025-12-01", json!("2025-12-31"));
    read(&e, a, "2026-12-31", json!("2027-01-01"));
    read(&e, c, "2026-03-01", Value::Null);
    let v = stats(&e, "2026");
    assert_eq!(v["year"], 2026);
    assert_eq!(v["books_finished"], 2);
    assert_eq!(v["readings_finished"], 3);
    // 年が違えば、別の集計
    let v = stats(&e, "2025");
    assert_eq!((v["books_finished"].as_i64(), v["readings_finished"].as_i64()), (Some(1), Some(1)));
    let v = stats(&e, "2027");
    assert_eq!((v["books_finished"].as_i64(), v["readings_finished"].as_i64()), (Some(1), Some(1)));
}

// AC-0004-02
#[test]
fn ac_0004_02_spent() {
    let e = env("02");
    let a = book(&e, "A");
    let b = book(&e, "B");
    buy(&e, a, "2025-12-31", 1000);
    buy(&e, a, "2026-01-01", 1500);
    buy(&e, b, "2026-06-15", 700);
    buy(&e, b, "2026-12-31", 0);
    buy(&e, a, "2027-01-01", 800);
    assert_eq!(stats(&e, "2026")["spent"], 2200);
    assert_eq!(stats(&e, "2025")["spent"], 1000);
    assert_eq!(stats(&e, "2027")["spent"], 800);
}

// AC-0004-03
#[test]
fn ac_0004_03_empty_year() {
    let e = env("03");
    let v = stats(&e, "2026");
    assert_eq!(v, json!({"year": 2026, "books_finished": 0, "readings_finished": 0, "spent": 0}));
    // 記録があっても、ほかの年だけなら 0
    let a = book(&e, "A");
    buy(&e, a, "2020-01-01", 100);
    read(&e, a, "2020-01-01", json!("2020-02-01"));
    assert_eq!(stats(&e, "2026"), json!({"year": 2026, "books_finished": 0, "readings_finished": 0, "spent": 0}));
}

// AC-0004-04
#[test]
fn ac_0004_04_reject_bad_year() {
    let e = env("04");
    let a = book(&e, "A");
    buy(&e, a, "2026-03-01", 100);
    read(&e, a, "2026-01-01", json!("2026-02-01"));
    for path in [
        "/api/stats/yearly",
        "/api/stats/yearly?",
        "/api/stats/yearly?year=abc",
        "/api/stats/yearly?year=26",
        "/api/stats/yearly?year=+2026",
        "/api/stats/yearly?year=2026.0",
        "/api/stats/yearly?year=",
        "/api/stats/yearly?year=12345",
        "/api/stats/yearly?other=2026",
    ] {
        let (s, v) = call(&e, "GET", path, Value::Null);
        assert_eq!(s, 400, "{path}");
        assert!(v["error"].is_string(), "{path}");
        assert!(v.get("books_finished").is_none(), "{path}");
    }
    // year が複数あるときは最初のものを使う
    for (path, want) in [
        ("/api/stats/yearly?year=abc&year=2026", 400),
        ("/api/stats/yearly?year=&year=2026", 400),
        ("/api/stats/yearly?year=2026&year=abc", 200),
    ] {
        assert_eq!(call(&e, "GET", path, Value::Null).0, want, "{path}");
    }
    // 年のほかの問い合わせが付いていても、year があれば通る
    let (s, _) = call(&e, "GET", "/api/stats/yearly?x=1&year=2026", Value::Null);
    assert_eq!(s, 200);
}

// AC-0004-05
#[test]
fn ac_0004_05_four_digit_year_with_leading_zero() {
    let e = env("05");
    let a = book(&e, "A");
    buy(&e, a, "2026-01-01", 100);
    read(&e, a, "2026-01-01", json!("2026-02-01"));
    for y in ["0000", "9999"] {
        assert_eq!(stats(&e, y)["spent"], 0);
    }
    assert_eq!(stats(&e, "0000")["year"], 0);
    let v = stats(&e, "0999");
    assert_eq!(v["year"], 999);
    assert_eq!((v["books_finished"].as_i64(), v["readings_finished"].as_i64(), v["spent"].as_i64()), (Some(0), Some(0), Some(0)));
    let a = book(&e, "A");
    buy(&e, a, "0999-05-05", 300);
    assert_eq!(stats(&e, "0999")["spent"], 300);
}
