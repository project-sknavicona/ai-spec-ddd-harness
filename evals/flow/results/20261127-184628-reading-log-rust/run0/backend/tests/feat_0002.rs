//! FEAT-0002：買った記録（API）の受入テスト。
use readinglog::acceptance::Handler;
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn setup() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f2-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn book(h: &Handler) -> i64 {
    let (s, b) = h.handle("POST", "/api/books", r#"{"title":"A","author":"X"}"#);
    assert_eq!(s, 201);
    serde_json::from_str::<Value>(&b).unwrap()["id"]
        .as_i64()
        .unwrap()
}

fn buy(h: &Handler, id: i64, body: &str) -> (u16, Value) {
    let (s, b) = h.handle("POST", &format!("/api/books/{id}/purchases"), body);
    (
        s,
        if b.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&b).unwrap()
        },
    )
}

fn purchases(h: &Handler, id: i64) -> Vec<Value> {
    let (_, b) = h.handle("GET", &format!("/api/books/{id}"), "");
    serde_json::from_str::<Value>(&b).unwrap()["purchases"]
        .as_array()
        .unwrap()
        .clone()
}

// AC-0002-01
#[test]
fn ac_0002_01_record_purchase() {
    let h = setup();
    let id = book(&h);
    let (s, p) = buy(
        &h,
        id,
        r#"{"date":"2026-01-15","place":"駅前書店","price":2400}"#,
    );
    assert_eq!(s, 201);
    assert!(p["id"].is_i64());
    assert_eq!(p["book_id"], id);
    assert_eq!(p["date"], "2026-01-15");
    assert_eq!(p["place"], "駅前書店");
    assert_eq!(p["price"], 2400);
    let all = purchases(&h, id);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0], p);
}

// AC-0002-02
#[test]
fn ac_0002_02_many_purchases_per_book() {
    let h = setup();
    let id = book(&h);
    assert_eq!(
        buy(&h, id, r#"{"date":"2026-01-15","place":"紙","price":2400}"#).0,
        201
    );
    assert_eq!(
        buy(&h, id, r#"{"date":"2026-02-01","place":"電子","price":0}"#).0,
        201
    );
    let all = purchases(&h, id);
    assert_eq!(all.len(), 2);
    assert_eq!(
        (
            all[0]["date"].as_str(),
            all[0]["place"].as_str(),
            all[0]["price"].as_i64()
        ),
        (Some("2026-01-15"), Some("紙"), Some(2400))
    );
    assert_eq!(
        (
            all[1]["date"].as_str(),
            all[1]["place"].as_str(),
            all[1]["price"].as_i64()
        ),
        (Some("2026-02-01"), Some("電子"), Some(0))
    );
}

// AC-0002-03
#[test]
fn ac_0002_03_invalid_date_is_400() {
    let h = setup();
    let id = book(&h);
    for d in ["2026-02-30", "2026/01/15", "2026-1-5", ""] {
        let body = format!(r#"{{"date":"{}","place":"x","price":1}}"#, d);
        assert_eq!(buy(&h, id, &body).0, 400, "{}", d);
    }
    assert_eq!(buy(&h, id, r#"{"place":"x","price":1}"#).0, 400);
    assert_eq!(buy(&h, id, "not json").0, 400);
    assert!(purchases(&h, id).is_empty());
}

// AC-0002-04
#[test]
fn ac_0002_04_invalid_price_or_place_is_400() {
    let h = setup();
    let id = book(&h);
    for body in [
        r#"{"date":"2026-01-15","place":"x","price":-1}"#,
        r#"{"date":"2026-01-15","place":"x","price":1.5}"#,
        r#"{"date":"2026-01-15","place":"x","price":"100"}"#,
        r#"{"date":"2026-01-15","place":"x","price":100.0}"#,
        r#"{"date":"2026-01-15","place":"x"}"#,
        r#"{"date":"2026-01-15","place":"","price":1}"#,
        r#"{"date":"2026-01-15","place":"   ","price":1}"#,
    ] {
        assert_eq!(buy(&h, id, body).0, 400, "{}", body);
    }
    assert!(purchases(&h, id).is_empty());
}

// AC-0002-05
#[test]
fn ac_0002_05_unknown_book_is_404() {
    let h = setup();
    assert_eq!(
        buy(&h, 999, r#"{"date":"2026-01-15","place":"x","price":1}"#).0,
        404
    );
}
