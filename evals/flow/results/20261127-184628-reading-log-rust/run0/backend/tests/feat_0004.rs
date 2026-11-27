//! FEAT-0004：年ごとの集計（API）の受入テスト。
use readinglog::acceptance::Handler;
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn setup() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f4-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn call(h: &Handler, m: &str, path: &str, body: &str) -> (u16, Value) {
    let (s, b) = h.handle(m, path, body);
    (
        s,
        if b.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&b).unwrap()
        },
    )
}

fn book(h: &Handler, title: &str) -> i64 {
    call(
        h,
        "POST",
        "/api/books",
        &format!(r#"{{"title":"{title}","author":"X"}}"#),
    )
    .1["id"]
        .as_i64()
        .unwrap()
}

fn buy(h: &Handler, b: i64, date: &str, price: i64) {
    let body = format!(r#"{{"date":"{date}","place":"x","price":{price}}}"#);
    assert_eq!(
        call(h, "POST", &format!("/api/books/{b}/purchases"), &body).0,
        201
    );
}

fn finish(h: &Handler, b: i64, started: &str, finished: Option<&str>) {
    let body = match finished {
        Some(f) => format!(r#"{{"started":"{started}","finished":"{f}"}}"#),
        None => format!(r#"{{"started":"{started}"}}"#),
    };
    assert_eq!(
        call(h, "POST", &format!("/api/books/{b}/readings"), &body).0,
        201
    );
}

fn stats(h: &Handler, year: i64) -> Value {
    let (s, v) = call(h, "GET", &format!("/api/stats/yearly?year={year}"), "");
    assert_eq!(s, 200);
    v
}

// AC-0004-01
#[test]
fn ac_0004_01_spent_counts_purchases_by_purchase_date() {
    let h = setup();
    let b = book(&h, "A");
    buy(&h, b, "2026-01-01", 1000);
    buy(&h, b, "2026-12-31", 2400);
    buy(&h, b, "2025-12-31", 500);
    buy(&h, b, "2027-01-01", 700);
    let v = stats(&h, 2026);
    assert_eq!(v["year"], 2026);
    assert_eq!(v["spent"], 3400);
}

// AC-0004-02
#[test]
fn ac_0004_02_finished_counts_by_finish_date() {
    let h = setup();
    let (a, b, c, d) = (book(&h, "A"), book(&h, "B"), book(&h, "C"), book(&h, "D"));
    finish(&h, a, "2026-02-01", Some("2026-02-10"));
    finish(&h, a, "2026-11-01", Some("2026-11-05"));
    finish(&h, b, "2026-05-01", Some("2026-06-01"));
    finish(&h, c, "2025-12-01", Some("2025-12-31"));
    finish(&h, d, "2026-03-01", None);
    let v = stats(&h, 2026);
    assert_eq!(v["books_finished"], 2);
    assert_eq!(v["readings_finished"], 3);
}

// AC-0004-03
#[test]
fn ac_0004_03_empty_year_is_zero() {
    let h = setup();
    let b = book(&h, "A");
    buy(&h, b, "2026-01-01", 1000);
    let v = stats(&h, 2030);
    assert_eq!(
        (
            v["books_finished"].as_i64(),
            v["readings_finished"].as_i64(),
            v["spent"].as_i64()
        ),
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(v["year"], 2030);
}

// AC-0004-04
#[test]
fn ac_0004_04_bad_year_is_400() {
    let h = setup();
    for path in [
        "/api/stats/yearly?year=abc",
        "/api/stats/yearly?year=26",
        "/api/stats/yearly?year=0999",
        "/api/stats/yearly?year=20260",
        "/api/stats/yearly?year=",
        "/api/stats/yearly",
    ] {
        assert_eq!(call(&h, "GET", path, "").0, 400, "{}", path);
    }
}

// AC-0004-03（記録が全く無い状態）
#[test]
fn ac_0004_03_no_records_at_all_is_zero() {
    let h = setup();
    let v = stats(&h, 2030);
    assert_eq!(
        (
            v["year"].as_i64(),
            v["books_finished"].as_i64(),
            v["readings_finished"].as_i64(),
            v["spent"].as_i64()
        ),
        (Some(2030), Some(0), Some(0), Some(0))
    );
}

// AC-0004-02（読み終えた日で数える。年をまたぐ記録と、年の端）
#[test]
fn ac_0004_02_counts_by_finish_date_across_years_and_edges() {
    let h = setup();
    let (a, b, c, d) = (book(&h, "A"), book(&h, "B"), book(&h, "C"), book(&h, "D"));
    finish(&h, a, "2025-12-20", Some("2026-01-01"));
    finish(&h, b, "2026-12-30", Some("2026-12-31"));
    finish(&h, c, "2026-12-30", Some("2027-01-01"));
    finish(&h, d, "2025-01-01", Some("2025-12-31"));
    let v = stats(&h, 2026);
    assert_eq!(
        (
            v["books_finished"].as_i64(),
            v["readings_finished"].as_i64(),
            v["spent"].as_i64()
        ),
        (Some(2), Some(2), Some(0))
    );
}

// AC-0004-04（detail：year が複数あるときは最初のものを読む）
#[test]
fn ac_0004_04_first_year_parameter_wins() {
    let h = setup();
    assert_eq!(
        call(&h, "GET", "/api/stats/yearly?year=2026&year=abc", "").0,
        200
    );
    assert_eq!(
        call(&h, "GET", "/api/stats/yearly?year=abc&year=2026", "").0,
        400
    );
}
