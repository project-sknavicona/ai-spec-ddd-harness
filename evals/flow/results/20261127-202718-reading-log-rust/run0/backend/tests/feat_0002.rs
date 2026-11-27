//! FEAT-0002 買った記録（API の受入基準）
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn handler() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p: PathBuf = std::env::temp_dir().join(format!("readinglog-feat0002-{}-{}.sqlite3", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn json_of(r: (u16, String)) -> (u16, Value) {
    (r.0, serde_json::from_str(&r.1).unwrap_or(Value::Null))
}

fn new_book(h: &Handler) -> i64 {
    let (s, b) = json_of(h.handle("POST", "/api/books", &json!({"title": "t", "author": "a"}).to_string()));
    assert_eq!(s, 201);
    b["id"].as_i64().unwrap()
}

fn purchase(h: &Handler, id: i64, body: Value) -> (u16, Value) {
    json_of(h.handle("POST", &format!("/api/books/{id}/purchases"), &body.to_string()))
}

fn purchases_of(h: &Handler, id: i64) -> Vec<Value> {
    let (s, b) = json_of(h.handle("GET", &format!("/api/books/{id}"), ""));
    assert_eq!(s, 200);
    b["purchases"].as_array().unwrap().clone()
}

// AC-0002-01
#[test]
fn ac_0002_01_record_a_purchase() {
    let h = handler();
    let id = new_book(&h);
    let (s, b) = purchase(&h, id, json!({"date": "2026-03-05", "place": "駅前の書店", "price": 1500}));
    assert_eq!(s, 201);
    assert!(b["id"].is_i64());
    assert_eq!(b["book_id"], id);
    assert_eq!(b["date"], "2026-03-05");
    assert_eq!(b["place"], "駅前の書店");
    assert_eq!(b["price"], 1500);
    assert_eq!(purchases_of(&h, id).len(), 1);
}

// 場所の前後の空白は除いて保存する（detail の決めたこと）
#[test]
fn detail_place_is_trimmed() {
    let h = handler();
    let id = new_book(&h);
    let (s, b) = purchase(&h, id, json!({"date": "2026-03-05", "place": "  書店  ", "price": 1}));
    assert_eq!((s, b["place"].as_str().unwrap()), (201, "書店"));
}

// AC-0002-02
#[test]
fn ac_0002_02_unknown_book_is_404() {
    let h = handler();
    let (s, _) = purchase(&h, 999, json!({"date": "2026-03-05", "place": "書店", "price": 1500}));
    assert_eq!(s, 404);
    let (s, b) = json_of(h.handle("GET", "/api/books", ""));
    assert_eq!((s, b.as_array().unwrap().len()), (200, 0));
}

// AC-0002-03
#[test]
fn ac_0002_03_price_zero_is_allowed() {
    let h = handler();
    let id = new_book(&h);
    let (s, b) = purchase(&h, id, json!({"date": "2026-03-05", "place": "もらった", "price": 0}));
    assert_eq!(s, 201);
    assert_eq!(b["price"], 0);
    // 上限は設けない（人は「0 以上の整数」とだけ決めた）
    let (s, b) = purchase(&h, id, json!({"date": "2026-03-05", "place": "高い本", "price": 1_000_000_000_i64}));
    assert_eq!(s, 201);
    assert_eq!(b["price"], 1_000_000_000_i64);
}

// AC-0002-04
#[test]
fn ac_0002_04_invalid_fields_are_rejected() {
    let h = handler();
    let id = new_book(&h);
    let ok = json!({"date": "2026-03-05", "place": "書店", "price": 1500});
    let mut bodies: Vec<Value> = Vec::new();
    for price in [json!(-1), json!(12.5), json!("1500"), json!(1500.0), json!(1e30), json!(null)] {
        let mut b = ok.clone();
        b["price"] = price;
        bodies.push(b);
    }
    for key in ["price", "place", "date"] {
        let mut b = ok.clone();
        b.as_object_mut().unwrap().remove(key);
        bodies.push(b);
    }
    let mut b = ok.clone();
    b["place"] = json!("   ");
    bodies.push(b);
    for body in bodies {
        let (s, v) = purchase(&h, id, body.clone());
        assert_eq!(s, 400, "{body}");
        assert!(v["error"].is_string());
        assert_eq!(purchases_of(&h, id).len(), 0, "{body}");
    }
    assert_eq!(h.handle("POST", &format!("/api/books/{id}/purchases"), "JSON ではない").0, 400);
    assert_eq!(purchases_of(&h, id).len(), 0);
}

// AC-0002-05
#[test]
fn ac_0002_05_invalid_dates_are_rejected() {
    let h = handler();
    let id = new_book(&h);
    for date in ["2026-02-30", "2026-13-01", "2026-3-5", "令和 8 年", "2026-02-29", "2026-04-31", "２０２６-03-05"] {
        let (s, _) = purchase(&h, id, json!({"date": date, "place": "書店", "price": 1}));
        assert_eq!(s, 400, "{date}");
    }
    assert_eq!(purchases_of(&h, id).len(), 0);
    let (s, _) = purchase(&h, id, json!({"date": "2024-02-29", "place": "書店", "price": 1}));
    assert_eq!(s, 201);
}

// AC-0002-06
#[test]
fn ac_0002_06_purchases_are_sorted_oldest_first() {
    let h = handler();
    let id = new_book(&h);
    for date in ["2026-05-01", "2025-12-31", "2026-01-15", "2026-01-15"] {
        let (s, _) = purchase(&h, id, json!({"date": date, "place": date, "price": 100}));
        assert_eq!(s, 201);
    }
    let dates: Vec<String> = purchases_of(&h, id).iter().map(|p| p["date"].as_str().unwrap().to_string()).collect();
    assert_eq!(dates, ["2025-12-31", "2026-01-15", "2026-01-15", "2026-05-01"]);
    let ids: Vec<i64> = purchases_of(&h, id).iter().filter(|p| p["date"] == "2026-01-15").map(|p| p["id"].as_i64().unwrap()).collect();
    assert!(ids[0] < ids[1]);
}

// INV-0001（買った記録を残した本は消せない。FEAT-0001 の AC-0001-11 の、買った記録の入口からの確かめ）
#[test]
fn inv_0001_book_with_a_purchase_cannot_be_deleted() {
    let h = handler();
    let id = new_book(&h);
    purchase(&h, id, json!({"date": "2026-03-05", "place": "書店", "price": 1500}));
    assert_eq!(h.handle("DELETE", &format!("/api/books/{id}"), "").0, 409);
}
