//! FEAT-0003 読んだ記録と学んだこと（API の受入基準）
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

fn handler() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p: PathBuf = std::env::temp_dir().join(format!("readinglog-feat0003-{}-{}.sqlite3", std::process::id(), n));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

fn json_of(r: (u16, String)) -> (u16, Value) {
    (r.0, serde_json::from_str(&r.1).unwrap_or(Value::Null))
}

fn new_book(h: &Handler) -> i64 {
    json_of(h.handle("POST", "/api/books", &json!({"title": "t", "author": "a"}).to_string())).1["id"]
        .as_i64()
        .unwrap()
}

fn reading(h: &Handler, book: i64, body: Value) -> (u16, Value) {
    json_of(h.handle("POST", &format!("/api/books/{book}/readings"), &body.to_string()))
}

fn note(h: &Handler, reading_id: i64, body: Value) -> (u16, Value) {
    json_of(h.handle("POST", &format!("/api/readings/{reading_id}/notes"), &body.to_string()))
}

fn detail(h: &Handler, book: i64) -> Value {
    let (s, b) = json_of(h.handle("GET", &format!("/api/books/{book}"), ""));
    assert_eq!(s, 200);
    b
}

// AC-0003-01
#[test]
fn ac_0003_01_record_a_reading_in_progress() {
    let h = handler();
    let id = new_book(&h);
    let (s, b) = reading(&h, id, json!({"started": "2026-04-01"}));
    assert_eq!(s, 201);
    assert!(b["id"].is_i64());
    assert_eq!(b["book_id"], id);
    assert_eq!(b["started"], "2026-04-01");
    assert!(b["finished"].is_null());
    let (s, b) = reading(&h, id, json!({"started": "2026-04-02", "finished": null}));
    assert_eq!(s, 201);
    assert!(b["finished"].is_null());
}

// AC-0003-02
#[test]
fn ac_0003_02_a_book_can_be_read_many_times() {
    let h = handler();
    let id = new_book(&h);
    assert_eq!(reading(&h, id, json!({"started": "2026-04-01", "finished": "2026-04-10"})).0, 201);
    assert_eq!(reading(&h, id, json!({"started": "2026-06-01", "finished": "2026-06-05"})).0, 201);
    assert_eq!(detail(&h, id)["readings"].as_array().unwrap().len(), 2);
}

// AC-0003-03
#[test]
fn ac_0003_03_unknown_book_is_404() {
    let h = handler();
    assert_eq!(reading(&h, 999, json!({"started": "2026-04-01"})).0, 404);
}

// AC-0003-04
#[test]
fn ac_0003_04_finished_before_started_is_rejected() {
    let h = handler();
    let id = new_book(&h);
    let (s, b) = reading(&h, id, json!({"started": "2026-04-10", "finished": "2026-04-09"}));
    assert_eq!(s, 400);
    assert!(b["error"].as_str().unwrap().contains("読み終えた日"));
    assert_eq!(detail(&h, id)["readings"].as_array().unwrap().len(), 0);
    let (s, _) = reading(&h, id, json!({"started": "2026-04-10", "finished": "2026-04-10"}));
    assert_eq!(s, 201);
}

// AC-0003-05
#[test]
fn ac_0003_05_missing_or_impossible_dates_are_rejected() {
    let h = handler();
    let id = new_book(&h);
    for body in [
        json!({}),
        json!({"finished": "2026-04-10"}),
        json!({"started": null}),
        json!({"started": "2026-02-30"}),
        json!({"started": "令和 8 年"}),
        json!({"started": "2026-04-01", "finished": "2026-13-01"}),
        json!({"started": "2026-04-01", "finished": 5}),
        json!({"started": 20260401}),
    ] {
        let (s, v) = reading(&h, id, body.clone());
        assert_eq!(s, 400, "{body}");
        assert!(v["error"].is_string());
        assert_eq!(detail(&h, id)["readings"].as_array().unwrap().len(), 0, "{body}");
    }
    assert_eq!(h.handle("POST", &format!("/api/books/{id}/readings"), "JSON ではない").0, 400);
}

// AC-0003-06
#[test]
fn ac_0003_06_notes_on_in_progress_and_finished_readings() {
    let h = handler();
    let id = new_book(&h);
    let (_, r1) = reading(&h, id, json!({"started": "2026-04-01"}));
    let (_, r2) = reading(&h, id, json!({"started": "2026-05-01", "finished": "2026-05-09"}));
    for r in [&r1, &r2] {
        let rid = r["id"].as_i64().unwrap();
        let (s, n) = note(&h, rid, json!({"text": "余白の使い方が面白い"}));
        assert_eq!(s, 201);
        assert!(n["id"].is_i64());
        assert_eq!(n["reading_id"], rid);
        assert_eq!(n["text"], "余白の使い方が面白い");
    }
}

// AC-0003-07
#[test]
fn ac_0003_07_empty_notes_are_rejected() {
    let h = handler();
    let id = new_book(&h);
    let (_, r) = reading(&h, id, json!({"started": "2026-04-01"}));
    let rid = r["id"].as_i64().unwrap();
    for body in [json!({"text": ""}), json!({"text": "   "}), json!({}), json!({"text": 5}), json!({"text": null})] {
        assert_eq!(note(&h, rid, body.clone()).0, 400, "{body}");
    }
    assert_eq!(h.handle("POST", &format!("/api/readings/{rid}/notes"), "JSON ではない").0, 400);
    assert_eq!(detail(&h, id)["readings"][0]["notes"].as_array().unwrap().len(), 0);
    // 前後の空白は除いて保存する（detail の決めたこと）
    let (s, n) = note(&h, rid, json!({"text": "  学んだ  "}));
    assert_eq!((s, n["text"].as_str().unwrap()), (201, "学んだ"));
}

// AC-0003-08
#[test]
fn ac_0003_08_unknown_reading_is_404() {
    let h = handler();
    assert_eq!(note(&h, 999, json!({"text": "x"})).0, 404);
    assert_eq!(h.handle("POST", "/api/readings/abc/notes", "{}").0, 404);
}

// AC-0003-09
#[test]
fn ac_0003_09_details_are_sorted_oldest_first() {
    let h = handler();
    let id = new_book(&h);
    reading(&h, id, json!({"started": "2026-06-01"}));
    let (_, mid) = reading(&h, id, json!({"started": "2026-01-10"}));
    reading(&h, id, json!({"started": "2026-03-20"}));
    let rid = mid["id"].as_i64().unwrap();
    note(&h, rid, json!({"text": "一つ目"}));
    note(&h, rid, json!({"text": "二つ目"}));
    for date in ["2026-05-01", "2025-12-31", "2026-01-15"] {
        h.handle("POST", &format!("/api/books/{id}/purchases"), &json!({"date": date, "place": "p", "price": 1}).to_string());
    }
    let d = detail(&h, id);
    let started: Vec<&str> = d["readings"].as_array().unwrap().iter().map(|r| r["started"].as_str().unwrap()).collect();
    assert_eq!(started, ["2026-01-10", "2026-03-20", "2026-06-01"]);
    let texts: Vec<&str> = d["readings"][0]["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["一つ目", "二つ目"]);
    assert_eq!(d["readings"][1]["notes"], json!([]));
    let dates: Vec<&str> = d["purchases"].as_array().unwrap().iter().map(|p| p["date"].as_str().unwrap()).collect();
    assert_eq!(dates, ["2025-12-31", "2026-01-15", "2026-05-01"]);
}

// 同じ日に読み始めた記録は、記録した順（id の小さい順）に並ぶ（detail の決めたこと）
#[test]
fn detail_same_day_readings_are_sorted_by_id() {
    let h = handler();
    let id = new_book(&h);
    let (_, a) = reading(&h, id, json!({"started": "2026-04-01"}));
    let (_, b) = reading(&h, id, json!({"started": "2026-04-01", "finished": "2026-04-02"}));
    let ids: Vec<i64> = detail(&h, id)["readings"].as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, [a["id"].as_i64().unwrap(), b["id"].as_i64().unwrap()]);
}

// INV-0001（読んだ記録のある本は消せない。FEAT-0001 の AC-0001-11 の、読んだ記録の入口からの確かめ）
#[test]
fn inv_0001_book_with_a_reading_cannot_be_deleted() {
    let h = handler();
    let id = new_book(&h);
    reading(&h, id, json!({"started": "2026-04-01"}));
    assert_eq!(h.handle("DELETE", &format!("/api/books/{id}"), "").0, 409);
}
