//! FEAT-0003 読んだ記録と学んだこと の受入テスト（入口の Handler を直接呼ぶ）。
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn handler() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f3-{}-{}.db", std::process::id(), n));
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

fn read(h: &Handler, book: i64, body: Value) -> (u16, Value) {
    call(h, "POST", &format!("/api/books/{book}/readings"), body)
}

fn note(h: &Handler, reading: i64, body: Value) -> (u16, Value) {
    call(h, "POST", &format!("/api/readings/{reading}/notes"), body)
}

fn readings(h: &Handler, book: i64) -> Vec<Value> {
    let (s, v) = call(h, "GET", &format!("/api/books/{book}"), Value::Null);
    assert_eq!(s, 200);
    v["readings"].as_array().unwrap().clone()
}

// AC-0003-01
#[test]
fn ac_0003_01_add_reading() {
    let h = handler();
    let b = add_book(&h);
    let (s, v) = read(&h, b, json!({"started": "2026-04-01", "finished": "2026-04-10"}));
    assert_eq!(s, 201);
    assert!(v["id"].is_i64());
    assert_eq!(v["book_id"], b);
    assert_eq!(v["started"], "2026-04-01");
    assert_eq!(v["finished"], "2026-04-10");
    assert_eq!(readings(&h, b).len(), 1);
}

// AC-0003-02
#[test]
fn ac_0003_02_many_unfinished_readings() {
    let h = handler();
    let b = add_book(&h);
    let (s1, v1) = read(&h, b, json!({"started": "2026-04-01"}));
    let (s2, v2) = read(&h, b, json!({"started": "2026-04-02", "finished": null}));
    assert_eq!((s1, s2), (201, 201));
    assert!(v1["finished"].is_null());
    assert!(v2["finished"].is_null());
    assert_eq!(readings(&h, b).len(), 2);
}

// AC-0003-03
#[test]
fn ac_0003_03_same_day_finish() {
    let h = handler();
    let b = add_book(&h);
    let (s, _) = read(&h, b, json!({"started": "2026-04-01", "finished": "2026-04-01"}));
    assert_eq!(s, 201);
}

// AC-0003-04
#[test]
fn ac_0003_04_unknown_book() {
    let h = handler();
    assert_eq!(read(&h, 9999, json!({"started": "2026-04-01"})).0, 404);
}

// AC-0003-05
#[test]
fn ac_0003_05_invalid_reading_rejected() {
    let h = handler();
    let b = add_book(&h);
    let bad = [
        json!({"started": "2026-04-10", "finished": "2026-04-09"}),
        json!({"started": "2026-13-01"}),
        json!({"finished": "2026-04-09"}),
        json!({"started": "2026-04-01", "finished": "2026-02-30"}),
    ];
    for body in bad {
        assert_eq!(read(&h, b, body.clone()).0, 400, "{body}");
    }
    assert_eq!(h.handle("POST", &format!("/api/books/{b}/readings"), "").0, 400);
    assert_eq!(readings(&h, b).len(), 0);
}

// AC-0003-06
#[test]
fn ac_0003_06_note_on_unfinished_reading() {
    let h = handler();
    let b = add_book(&h);
    let (_, r) = read(&h, b, json!({"started": "2026-04-01"}));
    let rid = r["id"].as_i64().unwrap();
    let (s, v) = note(&h, rid, json!({"text": "複利の考え方"}));
    assert_eq!(s, 201);
    assert!(v["id"].is_i64());
    assert_eq!(v["reading_id"], rid);
    assert_eq!(v["text"], "複利の考え方");
}

// AC-0003-07
#[test]
fn ac_0003_07_invalid_note_and_unknown_reading() {
    let h = handler();
    let b = add_book(&h);
    let (_, r) = read(&h, b, json!({"started": "2026-04-01"}));
    let rid = r["id"].as_i64().unwrap();
    assert_eq!(note(&h, rid, json!({"text": ""})).0, 400);
    assert_eq!(note(&h, rid, json!({"text": "   "})).0, 400);
    assert_eq!(note(&h, rid, json!({})).0, 400);
    assert_eq!(h.handle("POST", &format!("/api/readings/{rid}/notes"), "").0, 400);
    assert_eq!(note(&h, 9999, json!({"text": "x"})).0, 404);
    assert_eq!(readings(&h, b)[0]["notes"], json!([]));
}

// AC-0003-08
#[test]
fn ac_0003_08_order_of_readings_and_notes() {
    let h = handler();
    let b = add_book(&h);
    read(&h, b, json!({"started": "2026-06-01"}));
    let (_, later) = read(&h, b, json!({"started": "2026-02-01"}));
    let rid = later["id"].as_i64().unwrap();
    note(&h, rid, json!({"text": "甲"}));
    note(&h, rid, json!({"text": "乙"}));
    let rs = readings(&h, b);
    assert_eq!(rs[0]["started"], "2026-02-01");
    assert_eq!(rs[1]["started"], "2026-06-01");
    let texts: Vec<&str> = rs[0]["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!(texts, vec!["甲", "乙"]);
    assert_eq!(rs[1]["notes"], json!([]));
}

// AC-0003-10
#[test]
fn ac_0003_10_note_on_finished_reading() {
    let h = handler();
    let b = add_book(&h);
    let (_, r) = read(&h, b, json!({"started": "2026-04-01", "finished": "2026-04-05"}));
    let (s, _) = note(&h, r["id"].as_i64().unwrap(), json!({"text": "読後の気づき"}));
    assert_eq!(s, 201);
}

// AC-0003-11
#[test]
fn ac_0003_11_same_start_in_added_order() {
    let h = handler();
    let b = add_book(&h);
    read(&h, b, json!({"started": "2026-02-01", "finished": "2026-02-05"}));
    read(&h, b, json!({"started": "2026-02-01"}));
    let rs = readings(&h, b);
    assert_eq!(rs[0]["finished"], "2026-02-05");
    assert!(rs[1]["finished"].is_null());
}
