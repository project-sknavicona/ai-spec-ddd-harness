//! FEAT-0003 読んだ記録と学んだこと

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
    let dir = std::env::temp_dir().join(format!("readinglog-f3-{}-{}", name, std::process::id()));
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

fn register(e: &Env) -> i64 {
    let (s, v) = call(e, "POST", "/api/books", json!({"title": "T", "author": "A"}));
    assert_eq!(s, 201);
    v["id"].as_i64().unwrap()
}

fn read(e: &Env, book: i64, started: &str, finished: Value) -> i64 {
    let (s, v) = call(
        e,
        "POST",
        &format!("/api/books/{book}/readings"),
        json!({"started": started, "finished": finished}),
    );
    assert_eq!(s, 201, "{v}");
    v["id"].as_i64().unwrap()
}

fn readings(e: &Env, book: i64) -> Vec<Value> {
    let (s, v) = call(e, "GET", &format!("/api/books/{book}"), Value::Null);
    assert_eq!(s, 200);
    v["readings"].as_array().unwrap().clone()
}

// AC-0003-01
#[test]
fn ac_0003_01_record_reading() {
    let e = env("01");
    let id = register(&e);
    let path = format!("/api/books/{id}/readings");
    let (s, v) = call(&e, "POST", &path, json!({"started": "2026-04-01", "finished": "2026-04-10"}));
    assert_eq!(s, 201);
    assert!(v["id"].as_i64().is_some());
    assert_eq!(v["book_id"], id);
    assert_eq!(v["started"], "2026-04-01");
    assert_eq!(v["finished"], "2026-04-10");
    // finished を省略、finished を null にした場合は null で返る
    let (s, v) = call(&e, "POST", &path, json!({"started": "2026-05-01"}));
    assert_eq!(s, 201);
    assert!(v["finished"].is_null());
    let (s, v) = call(&e, "POST", &path, json!({"started": "2026-06-01", "finished": null}));
    assert_eq!(s, 201);
    assert!(v["finished"].is_null());
    let rs = readings(&e, id);
    assert_eq!(rs.len(), 3);
    assert_eq!((rs[0]["started"].as_str(), rs[0]["finished"].as_str()), (Some("2026-04-01"), Some("2026-04-10")));
    assert_eq!((rs[1]["started"].as_str(), rs[1]["finished"].as_str()), (Some("2026-05-01"), None));
    assert_eq!((rs[2]["started"].as_str(), rs[2]["finished"].as_str()), (Some("2026-06-01"), None));
}

// AC-0003-02
#[test]
fn ac_0003_02_many_in_progress_readings() {
    let e = env("02");
    let id = register(&e);
    read(&e, id, "2026-04-01", Value::Null);
    read(&e, id, "2026-05-01", Value::Null);
    let rs = readings(&e, id);
    assert_eq!(rs.len(), 2);
    assert!(rs.iter().all(|r| r["finished"].is_null()));
}

// AC-0003-03
#[test]
fn ac_0003_03_finished_before_started_is_rejected() {
    let e = env("03");
    let id = register(&e);
    let path = format!("/api/books/{id}/readings");
    let (s, _) = call(&e, "POST", &path, json!({"started": "2026-04-10", "finished": "2026-04-01"}));
    assert_eq!(s, 400);
    assert_eq!(readings(&e, id).len(), 0);
    let (s, _) = call(&e, "POST", &path, json!({"started": "2026-04-10", "finished": "2026-04-10"}));
    assert_eq!(s, 201);
    assert_eq!(readings(&e, id).len(), 1);
}

// AC-0003-04
#[test]
fn ac_0003_04_finish_reading_once() {
    let e = env("04");
    let id = register(&e);
    let r = read(&e, id, "2026-04-01", Value::Null);
    let (s, v) = call(&e, "PATCH", &format!("/api/readings/{r}"), json!({"finished": "2026-04-20"}));
    assert_eq!(s, 200);
    assert_eq!(v["id"], r);
    assert_eq!(v["book_id"], id);
    assert_eq!(v["started"], "2026-04-01");
    assert_eq!(v["finished"], "2026-04-20");
    assert!(v.get("notes").is_none());
    let (s, _) = call(&e, "PATCH", &format!("/api/readings/{r}"), json!({"finished": "2026-04-25"}));
    assert_eq!(s, 409);
    assert_eq!(readings(&e, id)[0]["finished"], "2026-04-20");
}

// AC-0003-05
#[test]
fn ac_0003_05_finish_reading_rejects_bad_input() {
    let e = env("05");
    let id = register(&e);
    let r = read(&e, id, "2026-04-10", Value::Null);
    let path = format!("/api/readings/{r}");
    for b in [
        json!({"finished": "2026-04-01"}),
        json!({}),
        json!({"finished": null}),
        json!({"finished": "2026-02-30"}),
        json!({"finished": 20260420}),
    ] {
        let (s, _) = call(&e, "PATCH", &path, b.clone());
        assert_eq!(s, 400, "{b}");
        assert!(readings(&e, id)[0]["finished"].is_null(), "{b}");
    }
    assert_eq!(e.handler.handle("PATCH", &path, "JSON ではない").0, 400);
    assert_eq!(call(&e, "PATCH", "/api/readings/999", json!({"finished": "2026-04-20"})).0, 404);
    assert_eq!(e.handler.handle("PATCH", "/api/readings/999", "JSON ではない").0, 404);
    for bad_id in ["abc", "007", "+1", "-1"] {
        assert_eq!(call(&e, "PATCH", &format!("/api/readings/{bad_id}"), json!({"finished": "2026-04-20"})).0, 404, "{bad_id}");
        assert_eq!(call(&e, "POST", &format!("/api/readings/{bad_id}/notes"), json!({"text": "x"})).0, 404, "{bad_id}");
        assert_eq!(call(&e, "POST", &format!("/api/books/{bad_id}/readings"), json!({"started": "2026-04-20"})).0, 404, "{bad_id}");
    }
}

// AC-0003-06
#[test]
fn ac_0003_06_record_notes() {
    let e = env("06");
    let id = register(&e);
    let r = read(&e, id, "2026-04-01", Value::Null);
    let path = format!("/api/readings/{r}/notes");
    let (s, v) = call(&e, "POST", &path, json!({"text": "余白の使い方"}));
    assert_eq!(s, 201);
    assert!(v["id"].as_i64().is_some());
    assert_eq!(v["reading_id"], r);
    assert_eq!(v["text"], "余白の使い方");
    let (s, v2) = call(&e, "POST", &path, json!({"text": "構成の考え方"}));
    assert_eq!(s, 201);
    assert_ne!(v["id"], v2["id"]);
    assert_eq!(v2["reading_id"], r);
    assert_eq!(v2["text"], "構成の考え方");
    let notes = readings(&e, id)[0]["notes"].as_array().unwrap().clone();
    let texts: Vec<&str> = notes.iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!(texts, vec!["余白の使い方", "構成の考え方"]);
}

// AC-0003-07
#[test]
fn ac_0003_07_detail_orders() {
    let e = env("07");
    let id = register(&e);
    let b = read(&e, id, "2026-06-01", Value::Null);
    let a = read(&e, id, "2026-04-01", json!("2026-04-30"));
    // 読み始めた日が同じなら、記録の古い順（id 順）
    let a2 = read(&e, id, "2026-04-01", Value::Null);
    for t in ["最初", "次"] {
        assert_eq!(call(&e, "POST", &format!("/api/readings/{a}/notes"), json!({"text": t})).0, 201);
    }
    let rs = readings(&e, id);
    let ids: Vec<i64> = rs.iter().map(|r| r["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, vec![a, a2, b]);
    let texts: Vec<&str> = rs[0]["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!(texts, vec!["最初", "次"]);
    assert_eq!(rs[2]["notes"], json!([]));
}

// AC-0003-08
#[test]
fn ac_0003_08_reject_invalid_records() {
    let e = env("08");
    let id = register(&e);
    let r = read(&e, id, "2026-04-01", Value::Null);
    let rpath = format!("/api/books/{id}/readings");
    let before = readings(&e, id).len();
    for b in [
        json!({}),
        json!({"finished": "2026-04-10"}),
        json!({"started": "2026-02-30"}),
        json!({"started": "2026/04/01"}),
        json!({"started": 20260401}),
        json!({"started": "2026-04-01", "finished": "2026-13-01"}),
        json!({"started": "2026-04-01", "finished": 5}),
    ] {
        let (s, _) = call(&e, "POST", &rpath, b.clone());
        assert_eq!(s, 400, "{b}");
        assert_eq!(readings(&e, id).len(), before, "{b}");
    }
    assert_eq!(e.handler.handle("POST", &rpath, "JSON ではない").0, 400);
    let npath = format!("/api/readings/{r}/notes");
    for b in [json!({}), json!({"text": ""}), json!({"text": "  \n "}), json!({"text": 5})] {
        let (s, _) = call(&e, "POST", &npath, b.clone());
        assert_eq!(s, 400, "{b}");
    }
    assert_eq!(e.handler.handle("POST", &npath, "JSON ではない").0, 400);
    assert_eq!(readings(&e, id)[0]["notes"], json!([]));
}

// AC-0003-08（AI が決めた細部：学んだことの文章は、書いたとおりに保存する）
#[test]
fn ac_0003_08_note_text_is_kept_as_written() {
    let e = env("08b");
    let id = register(&e);
    let r = read(&e, id, "2026-04-01", Value::Null);
    let (s, v) = call(&e, "POST", &format!("/api/readings/{r}/notes"), json!({"text": " 一行目\n二行目 "}));
    assert_eq!(s, 201);
    assert_eq!(v["text"], " 一行目\n二行目 ");
}

// AC-0003-09
#[test]
fn ac_0003_09_missing_targets_are_404() {
    let e = env("09");
    let ok = json!({"started": "2026-04-01"});
    assert_eq!(call(&e, "POST", "/api/books/999/readings", ok).0, 404);
    assert_eq!(e.handler.handle("POST", "/api/books/999/readings", "JSON ではない").0, 404);
    assert_eq!(call(&e, "POST", "/api/readings/999/notes", json!({"text": "x"})).0, 404);
    assert_eq!(e.handler.handle("POST", "/api/readings/999/notes", "JSON ではない").0, 404);
    assert_eq!(call(&e, "POST", "/api/readings/abc/notes", json!({"text": "x"})).0, 404);
}

// AC-0003-10
#[test]
fn ac_0003_10_already_finished_is_409_before_date_check() {
    let e = env("10");
    let id = register(&e);
    let r = read(&e, id, "2026-04-10", json!("2026-04-20"));
    let (s, _) = call(&e, "PATCH", &format!("/api/readings/{r}"), json!({"finished": "2026-04-01"}));
    assert_eq!(s, 409);
    assert_eq!(readings(&e, id)[0]["finished"], "2026-04-20");
}

// AC-0003-10（確かめる順：日付の形の 400 は、すでに読み終えている 409 より先）
#[test]
fn ac_0003_10_bad_date_form_is_400_before_409() {
    let e = env("10b");
    let id = register(&e);
    let r = read(&e, id, "2026-04-10", json!("2026-04-20"));
    let (s, _) = call(&e, "PATCH", &format!("/api/readings/{r}"), json!({"finished": "2026-02-30"}));
    assert_eq!(s, 400);
    assert_eq!(readings(&e, id)[0]["finished"], "2026-04-20");
}
