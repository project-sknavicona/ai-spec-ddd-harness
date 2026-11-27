//! FEAT-0003 読んだ記録と学んだこと（API の受入基準）
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

struct Fx {
    h: Handler,
    path: PathBuf,
}
impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// 今日（日本時間）を 2026-03-05 に固定した入口
fn fx() -> Fx {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("readinglog-ac0003-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&path);
    Fx { h: Handler::with_fixed_today(&path, "2026-03-05").unwrap(), path }
}

impl Fx {
    fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let b = if body.is_null() { String::new() } else { body.to_string() };
        let (s, t) = self.h.handle(method, path, &b);
        (s, if t.is_empty() { Value::Null } else { serde_json::from_str(&t).unwrap() })
    }
    fn book(&self) -> i64 {
        self.call("POST", "/api/books", json!({"title": "本", "author": "著者"})).1["id"].as_i64().unwrap()
    }
    fn read(&self, book: i64, body: Value) -> (u16, Value) {
        self.call("POST", &format!("/api/books/{book}/readings"), body)
    }
    fn readings(&self, book: i64) -> Vec<Value> {
        self.call("GET", &format!("/api/books/{book}"), Value::Null).1["readings"].as_array().unwrap().clone()
    }
    fn finish(&self, reading: i64, body: Value) -> (u16, Value) {
        self.call("PATCH", &format!("/api/readings/{reading}"), body)
    }
    fn note(&self, reading: i64, body: Value) -> (u16, Value) {
        self.call("POST", &format!("/api/readings/{reading}/notes"), body)
    }
    /// 読んだ記録が 1 件ある本（book, reading）
    fn reading_in_progress(&self) -> (i64, i64) {
        let b = self.book();
        let (_, r) = self.read(b, json!({"started": "2026-02-01"}));
        (b, r["id"].as_i64().unwrap())
    }
}

const RANGE: &str = "は 1000-01-01 から今日までの日付で入力してください";

// AC-0003-01
#[test]
fn ac_0003_01_record_a_finished_reading() {
    let f = fx();
    let b = f.book();
    let (s, r) = f.read(b, json!({"started": "2026-02-01", "finished": "2026-02-20"}));
    assert_eq!(s, 201);
    assert!(r["id"].is_i64());
    assert_eq!(r["book_id"], b);
    assert_eq!(r["started"], "2026-02-01");
    assert_eq!(r["finished"], "2026-02-20");
    assert_eq!(f.readings(b).len(), 1);
}

// AC-0003-02
#[test]
fn ac_0003_02_finished_may_be_omitted_or_null() {
    let f = fx();
    let b = f.book();
    let (s, r) = f.read(b, json!({"started": "2026-02-01"}));
    assert_eq!(s, 201);
    assert!(r["finished"].is_null());
    let f2 = fx();
    let b2 = f2.book();
    let (s, r) = f2.read(b2, json!({"started": "2026-02-01", "finished": null}));
    assert_eq!(s, 201);
    assert!(r["finished"].is_null());
}

// AC-0003-03
#[test]
fn ac_0003_03_read_the_same_book_again() {
    let f = fx();
    let b = f.book();
    f.read(b, json!({"started": "2026-01-01", "finished": "2026-01-10"}));
    let (s, _) = f.read(b, json!({"started": "2026-03-01"}));
    assert_eq!(s, 201);
    assert_eq!(f.readings(b).len(), 2);
}

// AC-0003-04
#[test]
fn ac_0003_04_invalid_dates() {
    let f = fx();
    let b = f.book();
    let cases = [
        (json!({"finished": "2026-02-01"}), "読み始めた日を入力してください".to_string()),
        (json!({"started": "2026-02-20", "finished": "2026-02-19"}), "読み終えた日は読み始めた日以後の日付で入力してください".to_string()),
        (json!({"started": "2999-01-01"}), format!("読み始めた日{RANGE}")),
        (json!({"started": "2026-02-01", "finished": "2999-01-01"}), format!("読み終えた日{RANGE}")),
        (json!({"started": "2026-13-01"}), format!("読み始めた日{RANGE}")),
        (json!({"started": "0999-12-31"}), format!("読み始めた日{RANGE}")),
    ];
    for (body, msg) in cases {
        let (s, v) = f.read(b, body.clone());
        assert_eq!(s, 400, "{body}");
        assert_eq!(v["error"], msg, "{body}");
    }
    assert_eq!(f.readings(b).len(), 0);
    assert_eq!(f.read(b, json!({"started": "2026-02-20", "finished": "2026-02-20"})).0, 201);
    assert_eq!(f.read(b, json!({"started": "1000-01-01"})).0, 201);
    assert_eq!(f.readings(b).len(), 2);
}

// AC-0003-05
#[test]
fn ac_0003_05_only_one_reading_in_progress() {
    let f = fx();
    let (b, _) = f.reading_in_progress();
    let (s, v) = f.read(b, json!({"started": "2026-03-01"}));
    assert_eq!(s, 409);
    assert_eq!(v["error"], "読書中の記録があるため、読み終えた日の無い記録は追加できません");
    assert_eq!(f.readings(b).len(), 1);
}

// AC-0003-06
#[test]
fn ac_0003_06_finished_reading_can_be_added_while_in_progress() {
    let f = fx();
    let (b, _) = f.reading_in_progress();
    let (s, _) = f.read(b, json!({"started": "2025-01-01", "finished": "2025-01-10"}));
    assert_eq!(s, 201);
    assert_eq!(f.readings(b).len(), 2);
}

// AC-0003-07
#[test]
fn ac_0003_07_finish_a_reading() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    let (s, v) = f.finish(r, json!({"finished": "2026-02-20"}));
    assert_eq!(s, 200);
    assert_eq!(v["id"], r);
    assert_eq!(v["started"], "2026-02-01");
    assert_eq!(v["finished"], "2026-02-20");
    assert_eq!(f.readings(b)[0]["finished"], "2026-02-20");
    let (s, e) = f.finish(r, json!({"finished": "2026-02-25"}));
    assert_eq!(s, 409);
    assert_eq!(e["error"], "すでに読み終えた記録です");
    assert_eq!(f.readings(b)[0]["finished"], "2026-02-20");
}

// AC-0003-08
#[test]
fn ac_0003_08_invalid_finish_dates() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    let cases = [
        (json!({"finished": "2026-01-31"}), "読み終えた日は読み始めた日以後の日付で入力してください".to_string()),
        (json!({"finished": "2999-01-01"}), format!("読み終えた日{RANGE}")),
        (json!({}), "読み終えた日を入力してください".to_string()),
        (json!({"finished": null}), "読み終えた日を入力してください".to_string()),
    ];
    for (body, msg) in cases {
        let (s, v) = f.finish(r, body.clone());
        assert_eq!(s, 400, "{body}");
        assert_eq!(v["error"], msg, "{body}");
    }
    assert!(f.readings(b)[0]["finished"].is_null());
    // 同じ日は通る
    let (s, v) = f.finish(r, json!({"finished": "2026-02-01"}));
    assert_eq!(s, 200);
    assert_eq!(v["finished"], "2026-02-01");
}

// AC-0003-09
#[test]
fn ac_0003_09_finish_unknown_reading_is_404() {
    assert_eq!(fx().finish(999, json!({"finished": "2026-02-20"})).0, 404);
}

// AC-0003-10
#[test]
fn ac_0003_10_after_finishing_a_new_reading_may_start() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    assert_eq!(f.finish(r, json!({"finished": "2026-02-20"})).0, 200);
    let (s, _) = f.read(b, json!({"started": "2026-03-01"}));
    assert_eq!(s, 201);
    assert_eq!(f.readings(b).len(), 2);
}

// AC-0003-11
#[test]
fn ac_0003_11_add_a_note() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    let (s, n) = f.note(r, json!({"text": "視点の置き方が学びだった"}));
    assert_eq!(s, 201);
    assert!(n["id"].is_i64());
    assert_eq!(n["reading_id"], r);
    assert_eq!(n["text"], "視点の置き方が学びだった");
    let notes = f.readings(b)[0]["notes"].as_array().unwrap().clone();
    assert_eq!(notes, vec![n]);
}

// AC-0003-12
#[test]
fn ac_0003_12_many_notes_in_order_while_reading() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    for t in ["一", "二", "三"] {
        assert_eq!(f.note(r, json!({"text": t})).0, 201);
    }
    let texts: Vec<String> = f.readings(b)[0]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(texts, vec!["一", "二", "三"]);
}

// AC-0003-13
#[test]
fn ac_0003_13_invalid_note_text() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    for body in [json!({}), json!({"text": ""}), json!({"text": "  　 "}), json!({"text": 5})] {
        let (s, v) = f.note(r, body.clone());
        assert_eq!(s, 400, "{body}");
        assert_eq!(v["error"], "学んだことを入力してください");
    }
    let (s, v) = f.note(r, json!({"text": "あ".repeat(10001)}));
    assert_eq!(s, 400);
    assert_eq!(v["error"], "学んだことは 10000 字までで入力してください");
    assert_eq!(f.readings(b)[0]["notes"].as_array().unwrap().len(), 0);
    assert_eq!(f.note(r, json!({"text": "あ".repeat(10000)})).0, 201);
}

// AC-0003-14
#[test]
fn ac_0003_14_note_for_unknown_reading_is_404() {
    assert_eq!(fx().note(999, json!({"text": "x"})).0, 404);
}

// AC-0003-21
#[test]
fn ac_0003_21_reading_for_unknown_book_is_404() {
    let f = fx();
    assert_eq!(f.read(999, json!({"started": "2026-02-01"})).0, 404);
    assert_eq!(f.read(999, json!({})).0, 404);
}

// AC-0003-22（判定の順：404、400、409）
#[test]
fn ac_0003_22_order_of_checks() {
    let f = fx();
    let b = f.book();
    let (_, done) = f.read(b, json!({"started": "2026-01-01", "finished": "2026-02-20"}));
    let (_, open) = f.read(b, json!({"started": "2026-03-01"}));
    let (done, open) = (done["id"].as_i64().unwrap(), open["id"].as_i64().unwrap());
    // すでに読み終えた記録に、同じ日付 → 409
    assert_eq!(f.finish(done, json!({"finished": "2026-02-20"})).0, 409);
    // すでに読み終えた記録に、不正な日付 → 409 ではなく 400
    assert_eq!(f.finish(done, json!({"finished": "2999-01-01"})).0, 400);
    // 読書中の記録に、読み終えた日以外の項目 → 400
    let (s, v) = f.finish(open, json!({"started": "2026-01-01"}));
    assert_eq!(s, 400);
    assert_eq!(v["error"], "読み終えた日以外は変えられません");
    let (s, _) = f.finish(open, json!({"finished": "2026-03-02", "started": "2026-01-01"}));
    assert_eq!(s, 400);
    let rs = f.readings(b);
    assert_eq!(rs[0]["finished"], "2026-02-20");
    assert!(rs[1]["finished"].is_null());
    assert_eq!(rs[1]["started"], "2026-03-01");
    let (s, v) = f.call("PATCH", &format!("/api/readings/{open}"), Value::Null);
    assert_eq!(s, 400);
    assert_eq!(v["error"], "要求の本文を読み取れません");
}

// AC-0003-23
#[test]
fn ac_0003_23_readings_and_notes_cannot_be_changed() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    let (_, n) = f.note(r, json!({"text": "学び"}));
    let nid = n["id"].as_i64().unwrap();
    for (m, p) in [
        ("PUT", format!("/api/readings/{r}")),
        ("DELETE", format!("/api/readings/{r}")),
        ("PUT", format!("/api/readings/{r}/notes/{nid}")),
        ("PATCH", format!("/api/readings/{r}/notes/{nid}")),
        ("DELETE", format!("/api/readings/{r}/notes/{nid}")),
        ("DELETE", format!("/api/books/{b}/readings/{r}")),
    ] {
        let (s, _) = f.call(m, &p, json!({"text": "変更", "started": "2020-01-01"}));
        assert_eq!(s, 404, "{m} {p}");
    }
    let rs = f.readings(b);
    assert_eq!(rs.len(), 1);
    assert_eq!(rs[0]["started"], "2026-02-01");
    assert!(rs[0]["finished"].is_null());
    assert_eq!(rs[0]["notes"].as_array().unwrap().len(), 1);
    assert_eq!(rs[0]["notes"][0]["text"], "学び");
}

// AC-0003-24（今日は日本時間。今日の日付は通り、明日は通らない）
#[test]
fn ac_0003_24_today_is_allowed_tomorrow_is_not() {
    let f = fx();
    let b = f.book();
    assert_eq!(f.read(b, json!({"started": "2026-03-05", "finished": "2026-03-05"})).0, 201);
    assert_eq!(f.read(b, json!({"started": "2026-03-06"})).0, 400);
    assert_eq!(f.read(b, json!({"started": "2026-03-05", "finished": "2026-03-06"})).0, 400);
}

// AC-0003-20（読んだ記録は読み始めた日の古い順、同じ日は id の小さい順。学んだことは記録した順）
#[test]
fn ac_0003_20_order_of_readings_and_notes() {
    let f = fx();
    let b = f.book();
    let (_, later) = f.read(b, json!({"started": "2026-02-01", "finished": "2026-02-02"}));
    let (_, _) = f.read(b, json!({"started": "2026-01-01", "finished": "2026-01-02"}));
    let (_, same_day) = f.read(b, json!({"started": "2026-02-01", "finished": "2026-02-03"}));
    let rs = f.readings(b);
    let starts: Vec<&str> = rs.iter().map(|r| r["started"].as_str().unwrap()).collect();
    assert_eq!(starts, vec!["2026-01-01", "2026-02-01", "2026-02-01"]);
    assert_eq!(rs[1]["id"], later["id"]);
    assert_eq!(rs[2]["id"], same_day["id"]);
    let rid = later["id"].as_i64().unwrap();
    for t in ["三番目に書く前に", "甲", "乙"] {
        f.note(rid, json!({"text": t}));
    }
    let texts: Vec<String> = f.readings(b)[1]["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(texts, vec!["三番目に書く前に", "甲", "乙"]);
}

// AC-0003-22（判定の順：記録が無いときは、入力が不正でも 404）
#[test]
fn ac_0003_22_unknown_reading_is_404_before_validation() {
    let f = fx();
    assert_eq!(f.finish(999, json!({"finished": "2999-01-01"})).0, 404);
    assert_eq!(f.finish(999, json!({"started": "2020-01-01"})).0, 404);
    assert_eq!(f.note(999, json!({"text": ""})).0, 404);
}

// AC-0003-08（読み終えた日を入れる入力の誤りも、読書中のまま残る）
#[test]
fn ac_0003_08_finish_with_invalid_date_keeps_reading_in_progress() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    assert_eq!(f.finish(r, json!({"finished": "2026-01-01"})).0, 400);
    assert!(f.readings(b)[0]["finished"].is_null());
    assert_eq!(f.finish(r, json!({"finished": "2026-02-20"})).0, 200);
}

// AC-0003-13（前後の空白は取り除いて保存し、字数も取り除いたあとで数える）
#[test]
fn ac_0003_13_note_text_is_trimmed() {
    let f = fx();
    let (b, r) = f.reading_in_progress();
    let (s, n) = f.note(r, json!({"text": "  学び  "}));
    assert_eq!(s, 201);
    assert_eq!(n["text"], "学び");
    let padded = format!(" {} ", "あ".repeat(10000));
    assert_eq!(f.note(r, json!({"text": padded})).0, 201);
    assert_eq!(f.readings(b)[0]["notes"].as_array().unwrap().len(), 2);
}

// AC-0003-24（今日は日本時間：UTC では前日の 15:00 から、その日の 14:59:59 まで）
#[test]
fn ac_0003_24_today_follows_japan_time() {
    // 日本時間 2026-03-05 00:00:00 = UTC 2026-03-04 15:00:00、23:59:59 = UTC 2026-03-05 14:59:59
    let start_of_day = 1_772_582_400 + 15 * 3600;
    for secs in [start_of_day, start_of_day + 86_399] {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("readinglog-ac0003-{}-{}.db", std::process::id(), n));
        let _ = std::fs::remove_file(&path);
        let f = Fx { h: Handler::with_fixed_time(&path, secs).unwrap(), path };
        let b = f.book();
        assert_eq!(f.read(b, json!({"started": "2026-03-05", "finished": "2026-03-05"})).0, 201, "{secs}");
        assert_eq!(f.read(b, json!({"started": "2026-03-06"})).0, 400, "{secs}");
    }
    // 1 秒前（日本時間で前日の 23:59:59）は、まだ 2026-03-05 を受け付けない
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("readinglog-ac0003-{}-{}.db", std::process::id(), n));
    let _ = std::fs::remove_file(&path);
    let f = Fx { h: Handler::with_fixed_time(&path, start_of_day - 1).unwrap(), path };
    let b = f.book();
    assert_eq!(f.read(b, json!({"started": "2026-03-05"})).0, 400);
    assert_eq!(f.read(b, json!({"started": "2026-03-04"})).0, 201);
}

// AC-0003-05（調べと挿入が別々でなく、保存の層でも守られる）
#[test]
fn ac_0003_05_concurrent_requests_cannot_open_two_readings() {
    let f = std::sync::Arc::new(fx());
    let b = f.book();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let f = f.clone();
            std::thread::spawn(move || f.read(b, json!({"started": "2026-03-01"})).0)
        })
        .collect();
    let codes: Vec<u16> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(codes.iter().filter(|c| **c == 201).count(), 1, "{codes:?}");
    assert_eq!(codes.iter().filter(|c| **c == 409).count(), 7, "{codes:?}");
    assert_eq!(f.readings(b).len(), 1);
}
