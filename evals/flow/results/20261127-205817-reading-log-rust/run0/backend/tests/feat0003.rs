//! FEAT-0003 年ごとの集計（API の部分）。画面の受入基準は frontend/tests にある。
mod common;
use common::*;
use serde_json::{json, Value};

/// 準備の呼び出しが成功（201）したことを確かめる。
fn ok(r: (u16, Value)) {
    assert_eq!(r.0, 201, "準備に失敗：{}", r.1);
}

fn stats(h: &readinglog::acceptance::Handler, query: &str) -> (u16, Value) {
    call(h, "GET", &format!("/api/stats/yearly{}", query), Value::Null)
}

// AC-0003-01
#[test]
fn ac_0003_01_count_books_and_readings_finished() {
    let (h, _d) = handler();
    let (a, b, c) = (new_book(&h), new_book(&h), new_book(&h));
    ok(reading(&h, a, "2026-01-01", Some("2026-01-10")));
    ok(reading(&h, a, "2026-02-01", Some("2026-02-10")));
    ok(reading(&h, b, "2026-03-01", Some("2026-03-10")));
    ok(reading(&h, b, "2025-03-01", Some("2025-03-10")));
    ok(reading(&h, c, "2026-04-01", None));
    let (s, v) = stats(&h, "?year=2026");
    assert_eq!(s, 200);
    assert_eq!(v, json!({"year": 2026, "books_finished": 2, "readings_finished": 3, "spent": 0}));
}

// AC-0003-02
// 読み終えた日 2026-12-31 と 2027-01-01 は、今日（2026-06-15）より後なので API では記録できない。表に直接入れて確かめる。
#[test]
fn ac_0003_02_year_boundaries_of_finished_dates() {
    let (h, d) = handler();
    let conn = rusqlite::Connection::open(d.path().join("t.sqlite")).unwrap();
    for finished in ["2025-12-31", "2026-01-01", "2026-12-31", "2027-01-01"] {
        let b = new_book(&h);
        conn.execute(
            "INSERT INTO readings (book_id, started, finished) VALUES (?1, '2025-01-01', ?2)",
            rusqlite::params![b, finished],
        )
        .unwrap();
    }
    let (_, v) = stats(&h, "?year=2026");
    assert_eq!(v["readings_finished"], 2);
    assert_eq!(v["books_finished"], 2);
}

// AC-0003-03
#[test]
fn ac_0003_03_reading_started_in_previous_year() {
    let (h, _d) = handler();
    let b = new_book(&h);
    ok(reading(&h, b, "2025-12-20", Some("2026-01-05")));
    assert_eq!(stats(&h, "?year=2026").1["readings_finished"], 1);
    assert_eq!(stats(&h, "?year=2025").1["readings_finished"], 0);
}

// AC-0003-04
#[test]
fn ac_0003_04_spent_by_purchase_date() {
    let (h, _d) = handler();
    let b = new_book(&h);
    for (date, price) in [("2026-01-01", 1500), ("2026-12-31", 800), ("2025-12-31", 999), ("2027-01-01", 700)] {
        ok(purchase(&h, b, date, "店", json!(price)));
    }
    assert_eq!(stats(&h, "?year=2026").1["spent"], 2300);
}

// AC-0003-05
#[test]
fn ac_0003_05_empty_years_are_zero() {
    let (h, _d) = handler();
    for y in [2026, 2099] {
        let (s, v) = stats(&h, &format!("?year={}", y));
        assert_eq!(s, 200);
        assert_eq!(v, json!({"year": y, "books_finished": 0, "readings_finished": 0, "spent": 0}));
    }
}

// AC-0003-06
#[test]
fn ac_0003_06_future_year_spent() {
    let (h, _d) = handler();
    let b = new_book(&h);
    ok(purchase(&h, b, "2099-05-01", "予約", json!(3000)));
    assert_eq!(stats(&h, "?year=2099").1["spent"], 3000);
}

// AC-0003-07
#[test]
fn ac_0003_07_bad_year() {
    let (h, _d) = handler();
    for q in ["", "?year=abc", "?year=0", "?year=10000", "?year=-1", "?year=2026.5", "?year=２０２６", "?year=", "?year=+2026", "?year=%202026", "?year=0002"] {
        let (s, v) = stats(&h, q);
        assert_eq!(s, 400, "{}", q);
        assert_eq!(v["error"], "年は 1 から 9999 の整数で入力してください");
    }
}
