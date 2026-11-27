//! FEAT-0003：読んだ記録と学んだこと（API）の受入テスト。
use readinglog::acceptance::Handler;
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn setup() -> Handler {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("readinglog-f3-{}-{}.db", std::process::id(), n));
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

fn book(h: &Handler) -> i64 {
    call(h, "POST", "/api/books", r#"{"title":"A","author":"X"}"#).1["id"]
        .as_i64()
        .unwrap()
}

fn read(h: &Handler, book: i64, body: &str) -> (u16, Value) {
    call(h, "POST", &format!("/api/books/{book}/readings"), body)
}

fn readings(h: &Handler, book: i64) -> Vec<Value> {
    call(h, "GET", &format!("/api/books/{book}"), "").1["readings"]
        .as_array()
        .unwrap()
        .clone()
}

fn open_reading(h: &Handler, b: i64, started: &str) -> i64 {
    let (s, r) = read(h, b, &format!(r#"{{"started":"{started}"}}"#));
    assert_eq!(s, 201);
    r["id"].as_i64().unwrap()
}

// AC-0003-01
#[test]
fn ac_0003_01_record_open_reading() {
    let h = setup();
    let b = book(&h);
    let (s, r) = read(&h, b, r#"{"started":"2026-02-01"}"#);
    assert_eq!(s, 201);
    assert!(r["id"].is_i64());
    assert_eq!(r["book_id"], b);
    assert_eq!(r["started"], "2026-02-01");
    assert_eq!(r["finished"], Value::Null);
    let (s, r) = read(&h, book(&h), r#"{"started":"2026-02-01","finished":null}"#);
    assert_eq!((s, &r["finished"]), (201, &Value::Null));
}

// AC-0003-02
#[test]
fn ac_0003_02_same_day_is_allowed() {
    let h = setup();
    let b = book(&h);
    let (s, r) = read(&h, b, r#"{"started":"2026-02-01","finished":"2026-02-01"}"#);
    assert_eq!(s, 201);
    assert_eq!(r["finished"], "2026-02-01");
}

// AC-0003-03
#[test]
fn ac_0003_03_second_open_reading_is_409() {
    let h = setup();
    let b = book(&h);
    open_reading(&h, b, "2026-02-01");
    assert_eq!(read(&h, b, r#"{"started":"2026-03-01"}"#).0, 409);
    assert_eq!(readings(&h, b).len(), 1);
}

// AC-0003-04
#[test]
fn ac_0003_04_finished_readings_do_not_block() {
    let h = setup();
    let b = book(&h);
    assert_eq!(
        read(&h, b, r#"{"started":"2026-01-01","finished":"2026-01-09"}"#).0,
        201
    );
    assert_eq!(read(&h, b, r#"{"started":"2026-02-01"}"#).0, 201);
    assert_eq!(
        read(&h, b, r#"{"started":"2026-03-01","finished":"2026-03-05"}"#).0,
        201
    );
    assert_eq!(readings(&h, b).len(), 3);
}

// AC-0003-05
#[test]
fn ac_0003_05_bad_dates_are_400() {
    let h = setup();
    let b = book(&h);
    for body in [
        r#"{"started":"2026-02-10","finished":"2026-02-09"}"#,
        r#"{"started":"2026-13-01"}"#,
        r#"{"started":"2026-02-10","finished":"2026-02-30"}"#,
        r#"{"started":"2026-02-10","finished":5}"#,
        r#"{"finished":"2026-02-10"}"#,
        "not json",
    ] {
        assert_eq!(read(&h, b, body).0, 400, "{}", body);
    }
    assert!(readings(&h, b).is_empty());
}

// AC-0003-06
#[test]
fn ac_0003_06_unknown_book_is_404() {
    let h = setup();
    assert_eq!(read(&h, 999, r#"{"started":"2026-02-01"}"#).0, 404);
}

// AC-0003-07
#[test]
fn ac_0003_07_finish_an_open_reading() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-01");
    let (s, r) = call(
        &h,
        "PATCH",
        &format!("/api/readings/{id}"),
        r#"{"finished":"2026-02-20"}"#,
    );
    assert_eq!(s, 200);
    assert_eq!(r["id"], id);
    assert_eq!(r["started"], "2026-02-01");
    assert_eq!(r["finished"], "2026-02-20");
    let all = readings(&h, b);
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0]["started"].as_str(), all[0]["finished"].as_str()),
        (Some("2026-02-01"), Some("2026-02-20"))
    );
}

// AC-0003-08
#[test]
fn ac_0003_08_new_open_reading_after_finishing() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-01");
    assert_eq!(
        call(
            &h,
            "PATCH",
            &format!("/api/readings/{id}"),
            r#"{"finished":"2026-02-20"}"#
        )
        .0,
        200
    );
    assert_eq!(read(&h, b, r#"{"started":"2026-03-01"}"#).0, 201);
}

// AC-0003-09
#[test]
fn ac_0003_09_finished_reading_is_not_rewritten() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-01");
    let path = format!("/api/readings/{id}");
    assert_eq!(
        call(&h, "PATCH", &path, r#"{"finished":"2026-02-20"}"#).0,
        200
    );
    assert_eq!(
        call(&h, "PATCH", &path, r#"{"finished":"2026-02-25"}"#).0,
        409
    );
    assert_eq!(
        call(&h, "PATCH", &path, r#"{"finished":"2026-02-20"}"#).0,
        409
    );
    assert_eq!(readings(&h, b)[0]["finished"], "2026-02-20");
}

// AC-0003-10
#[test]
fn ac_0003_10_bad_finished_is_400() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-10");
    let path = format!("/api/readings/{id}");
    for body in [
        r#"{"finished":"2026-02-09"}"#,
        r#"{"finished":"2026-02-30"}"#,
        "{}",
        r#"{"finished":null}"#,
    ] {
        assert_eq!(call(&h, "PATCH", &path, body).0, 400, "{}", body);
    }
    assert_eq!(readings(&h, b)[0]["finished"], Value::Null);
}

// AC-0003-11
#[test]
fn ac_0003_11_finish_unknown_reading_is_404() {
    let h = setup();
    assert_eq!(
        call(
            &h,
            "PATCH",
            "/api/readings/999",
            r#"{"finished":"2026-02-20"}"#
        )
        .0,
        404
    );
}

// AC-0003-12
#[test]
fn ac_0003_12_record_notes_in_order() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-01");
    let path = format!("/api/readings/{id}/notes");
    let (s, n) = call(&h, "POST", &path, r#"{"text":"テストを先に書く"}"#);
    assert_eq!(s, 201);
    assert!(n["id"].is_i64());
    assert_eq!(n["reading_id"], id);
    assert_eq!(n["text"], "テストを先に書く");
    assert_eq!(call(&h, "POST", &path, r#"{"text":"二つ目"}"#).0, 201);
    let notes = readings(&h, b)[0]["notes"].as_array().unwrap().clone();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0]["text"], "テストを先に書く");
    assert_eq!(notes[1]["text"], "二つ目");
}

// AC-0003-13
#[test]
fn ac_0003_13_empty_note_is_400() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-01");
    let path = format!("/api/readings/{id}/notes");
    for body in [r#"{"text":""}"#, r#"{"text":"  "}"#, "{}"] {
        assert_eq!(call(&h, "POST", &path, body).0, 400, "{}", body);
    }
    assert!(readings(&h, b)[0]["notes"].as_array().unwrap().is_empty());
}

// AC-0003-14
#[test]
fn ac_0003_14_note_for_unknown_reading_is_404() {
    let h = setup();
    assert_eq!(
        call(&h, "POST", "/api/readings/999/notes", r#"{"text":"x"}"#).0,
        404
    );
}

// AC-0003-15
#[test]
fn ac_0003_15_finish_on_the_same_day() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-01");
    let (s, r) = call(
        &h,
        "PATCH",
        &format!("/api/readings/{id}"),
        r#"{"finished":"2026-02-01"}"#,
    );
    assert_eq!((s, r["finished"].as_str()), (200, Some("2026-02-01")));
}

// AC-0003-10（detail：確かめる順は 404、400、409。読み終えた記録でも、前後が逆なら 400）
#[test]
fn ac_0003_10_validation_comes_before_conflict() {
    let h = setup();
    let b = book(&h);
    let id = open_reading(&h, b, "2026-02-10");
    let path = format!("/api/readings/{id}");
    assert_eq!(
        call(&h, "PATCH", &path, r#"{"finished":"2026-02-20"}"#).0,
        200
    );
    assert_eq!(
        call(&h, "PATCH", &path, r#"{"finished":"2026-02-09"}"#).0,
        400
    );
    assert_eq!(
        call(&h, "PATCH", &path, r#"{"finished":"2026-02-30"}"#).0,
        400
    );
    assert_eq!(
        call(&h, "PATCH", "/api/readings/999", r#"{"finished":"bad"}"#).0,
        404
    );
}

// AC-0003-03（detail：読み終えていない記録があっても、不正な日付は 400）
#[test]
fn ac_0003_03_validation_comes_before_open_reading_conflict() {
    let h = setup();
    let b = book(&h);
    open_reading(&h, b, "2026-02-01");
    assert_eq!(read(&h, b, r#"{"started":"2026-13-01"}"#).0, 400);
}
