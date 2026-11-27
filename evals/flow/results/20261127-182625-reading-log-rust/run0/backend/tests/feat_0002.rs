//! FEAT-0002 買った記録 の受入テスト（入口の Handler を直接呼ぶ）。
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn handler() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f2-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn call(h: &Handler, m: &str, p: &str, body: Value) -> (u16, Value) {
    let b = if body.is_null() { String::new() } else { body.to_string() };
    let (s, out) = h.handle(m, p, &b);
    (s, if out.is_empty() { Value::Null } else { serde_json::from_str(&out).unwrap() })
}

fn add_book(h: &Handler) -> i64 {
    let (s, v) = call(h, "POST", "/api/books", json!({"title": "本", "author": "著者"}));
    assert_eq!(s, 201);
    v["id"].as_i64().unwrap()
}

fn buy(h: &Handler, id: i64, date: &str, place: &str, price: i64) -> (u16, Value) {
    call(h, "POST", &format!("/api/books/{id}/purchases"), json!({"date": date, "place": place, "price": price}))
}

fn purchases(h: &Handler, id: i64) -> Vec<Value> {
    let (s, v) = call(h, "GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    v["purchases"].as_array().unwrap().clone()
}

// AC-0002-01
#[test]
fn ac_0002_01_add_purchase() {
    let h = handler();
    let id = add_book(&h);
    let (s, v) = buy(&h, id, "2026-03-01", "丸善", 1500);
    assert_eq!(s, 201);
    assert!(v["id"].is_i64());
    assert_eq!(v["book_id"], id);
    assert_eq!(v["date"], "2026-03-01");
    assert_eq!(v["place"], "丸善");
    assert_eq!(v["price"], 1500);
    assert_eq!(purchases(&h, id).len(), 1);
}

// AC-0002-02
#[test]
fn ac_0002_02_zero_price_allowed() {
    let h = handler();
    let id = add_book(&h);
    let (s, v) = buy(&h, id, "2026-03-01", "もらった", 0);
    assert_eq!(s, 201);
    assert_eq!(v["price"], 0);
}

// AC-0002-03
#[test]
fn ac_0002_03_unknown_book() {
    let h = handler();
    assert_eq!(buy(&h, 9999, "2026-03-01", "店", 100).0, 404);
}

// AC-0002-04
#[test]
fn ac_0002_04_invalid_purchase_rejected() {
    let h = handler();
    let id = add_book(&h);
    let path = format!("/api/books/{id}/purchases");
    let bad = [
        json!({"date": "2026-03-01", "place": "店", "price": -1}),
        json!({"date": "2026-03-01", "place": "店", "price": 1.5}),
        json!({"date": "2026-03-01", "place": "店", "price": "1500"}),
        json!({"date": "2026-03-01", "place": "店"}),
        json!({"date": "2026-02-30", "place": "店", "price": 100}),
        json!({"date": "2026-3-1", "place": "店", "price": 100}),
        json!({"place": "店", "price": 100}),
        json!({"date": "2026-03-01", "place": "", "price": 100}),
        json!({"date": "2026-03-01", "place": "   ", "price": 100}),
    ];
    for b in bad {
        assert_eq!(call(&h, "POST", &path, b.clone()).0, 400, "{b}");
    }
    assert_eq!(h.handle("POST", &path, "").0, 400);
    assert_eq!(purchases(&h, id).len(), 0);
}

// AC-0002-05
#[test]
fn ac_0002_05_purchases_oldest_first() {
    let h = handler();
    let id = add_book(&h);
    buy(&h, id, "2026-05-01", "後", 100);
    buy(&h, id, "2026-01-01", "先", 100);
    let dates: Vec<String> = purchases(&h, id).iter().map(|p| p["date"].as_str().unwrap().to_string()).collect();
    assert_eq!(dates, vec!["2026-01-01", "2026-05-01"]);
}

// AC-0002-07
#[test]
fn ac_0002_07_same_day_in_added_order() {
    let h = handler();
    let id = add_book(&h);
    buy(&h, id, "2026-01-01", "甲", 100);
    buy(&h, id, "2026-01-01", "乙", 100);
    let places: Vec<String> = purchases(&h, id).iter().map(|p| p["place"].as_str().unwrap().to_string()).collect();
    assert_eq!(places, vec!["甲", "乙"]);
}
