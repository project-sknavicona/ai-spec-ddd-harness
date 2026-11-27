//! FEAT-0002 本ごとの履歴（API の部分）。画面の受入基準は frontend/tests にある。
mod common;
use common::*;
use serde_json::{json, Value};

// AC-0002-01
#[test]
fn ac_0002_01_record_purchase() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let (s, p) = purchase(&h, b, "2026-03-01", "神保町の古書店", json!(1500));
    assert_eq!(s, 201);
    assert_eq!(p["book_id"], b);
    assert_eq!(p["date"], "2026-03-01");
    assert_eq!(p["place"], "神保町の古書店");
    assert_eq!(p["price"], 1500);
    assert!(p["id"].is_i64());
    let listed = &get_book(&h, b)["purchases"];
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0], p);
}

// AC-0002-03
#[test]
fn ac_0002_03_bad_price() {
    let (h, _d) = handler();
    let b = new_book(&h);
    for price in [json!(-1), json!(1.5), json!("abc")] {
        let (s, e) = purchase(&h, b, "2026-03-01", "店", price);
        assert_eq!(s, 400);
        assert_eq!(e["error"], "価格は 0 以上の整数で入力してください");
    }
    assert_eq!(get_book(&h, b)["purchases"].as_array().unwrap().len(), 0);
}

// AC-0002-04
#[test]
fn ac_0002_04_empty_place() {
    let (h, _d) = handler();
    let b = new_book(&h);
    for place in ["", "   "] {
        let (s, e) = purchase(&h, b, "2026-03-01", place, json!(100));
        assert_eq!(s, 400);
        assert_eq!(e["error"], "場所を入力してください");
    }
    assert_eq!(get_book(&h, b)["purchases"].as_array().unwrap().len(), 0);
}

// AC-0002-05
#[test]
fn ac_0002_05_bad_purchase_date() {
    let (h, _d) = handler();
    let b = new_book(&h);
    for date in ["2026/03/01", "2026-02-30", "", "2026-3-1"] {
        let (s, e) = purchase(&h, b, date, "店", json!(100));
        assert_eq!(s, 400, "{}", date);
        assert_eq!(e["error"], "日付は YYYY-MM-DD の形で入力してください");
    }
    assert_eq!(get_book(&h, b)["purchases"].as_array().unwrap().len(), 0);
}

// AC-0002-06
#[test]
fn ac_0002_06_zero_price_and_future_date_are_allowed() {
    let (h, _d) = handler();
    let b = new_book(&h);
    assert_eq!(purchase(&h, b, "2099-01-01", "予約", json!(0)).0, 201);
    let saved = &get_book(&h, b)["purchases"][0];
    assert_eq!((saved["price"].as_i64(), saved["date"].as_str()), (Some(0), Some("2099-01-01")));
}

// AC-0002-07
#[test]
fn ac_0002_07_purchase_for_missing_book() {
    let (h, _d) = handler();
    assert_eq!(purchase(&h, 999, "2026-03-01", "店", json!(1)).0, 404);
}

// AC-0002-08
#[test]
fn ac_0002_08_purchase_cannot_be_changed_or_deleted() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = purchase(&h, b, "2026-03-01", "店", json!(100)).1["id"].as_i64().unwrap();
    for m in ["PUT", "PATCH", "DELETE"] {
        let (s, _) = call(&h, m, &format!("/api/purchases/{}", id), json!({"price": 1}));
        assert!(s == 404 || s == 405, "{} {}", m, s);
    }
    let p = &get_book(&h, b)["purchases"][0];
    assert_eq!((p["price"].as_i64(), p["place"].as_str(), p["date"].as_str()), (Some(100), Some("店"), Some("2026-03-01")));
}

// AC-0002-09
#[test]
fn ac_0002_09_record_reading_in_progress() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let (s, r) = reading(&h, b, "2026-04-01", None);
    assert_eq!(s, 201);
    assert_eq!(r["book_id"], b);
    assert_eq!(r["started"], "2026-04-01");
    assert!(r["finished"].is_null());
    assert!(r["id"].is_i64());
    assert_eq!(get_book(&h, b)["readings"][0]["id"], r["id"]);
}

// AC-0002-11
#[test]
fn ac_0002_11_same_day_finish_is_allowed() {
    let (h, _d) = handler();
    let b = new_book(&h);
    assert_eq!(reading(&h, b, "2026-04-10", Some("2026-04-10")).0, 201);
}

// AC-0002-12
#[test]
fn ac_0002_12_finish_before_start() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let (s, e) = reading(&h, b, "2026-04-02", Some("2026-04-01"));
    assert_eq!(s, 400);
    assert_eq!(e["error"], "読み終えた日は読み始めた日以降にしてください");
    assert_eq!(get_book(&h, b)["readings"].as_array().unwrap().len(), 0);
}

// AC-0002-13（今日は 2026-06-15 に固定）
#[test]
fn ac_0002_13_future_dates() {
    let (h, _d) = handler();
    let b = new_book(&h);
    assert_eq!(reading(&h, b, "2026-06-15", Some("2026-06-15")).0, 201);
    let (s, e) = reading(&h, b, "2026-06-16", None);
    assert_eq!(s, 400);
    assert_eq!(e["error"], "日付は今日以前にしてください");
    let (s, e) = reading(&h, b, "2026-06-01", Some("2026-06-16"));
    assert_eq!(s, 400);
    assert_eq!(e["error"], "日付は今日以前にしてください");
}

// AC-0002-14
#[test]
fn ac_0002_14_only_one_reading_in_progress() {
    let (h, _d) = handler();
    let b = new_book(&h);
    assert_eq!(reading(&h, b, "2026-04-01", None).0, 201);
    let (s, e) = reading(&h, b, "2026-05-01", None);
    assert_eq!(s, 409);
    assert_eq!(e["error"], "この本には読書中の記録がすでにあります");
    assert_eq!(get_book(&h, b)["readings"].as_array().unwrap().len(), 1);
}

// AC-0002-15
#[test]
fn ac_0002_15_finished_readings_do_not_block() {
    let (h, _d) = handler();
    let b = new_book(&h);
    assert_eq!(reading(&h, b, "2026-01-01", Some("2026-01-10")).0, 201);
    assert_eq!(reading(&h, b, "2026-02-01", Some("2026-02-10")).0, 201);
    assert_eq!(reading(&h, b, "2026-03-01", None).0, 201);
}

// AC-0002-16
#[test]
fn ac_0002_16_reading_for_missing_book() {
    let (h, _d) = handler();
    assert_eq!(reading(&h, 999, "2026-04-01", None).0, 404);
}

fn patch(h: &readinglog::acceptance::Handler, id: i64, body: Value) -> (u16, Value) {
    call(h, "PATCH", &format!("/api/readings/{}", id), body)
}

// AC-0002-17
#[test]
fn ac_0002_17_set_finished_later() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", None).1["id"].as_i64().unwrap();
    let (s, r) = patch(&h, id, json!({"finished": "2026-04-20"}));
    assert_eq!(s, 200);
    assert_eq!(r["finished"], "2026-04-20");
    assert_eq!(r["started"], "2026-04-01");
    assert_eq!(get_book(&h, b)["readings"][0]["finished"], "2026-04-20");
}

// AC-0002-19
#[test]
fn ac_0002_19_correct_dates() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", Some("2026-04-20")).1["id"].as_i64().unwrap();
    let (s, r) = patch(&h, id, json!({"started": "2026-03-30"}));
    assert_eq!((s, r["started"].as_str()), (200, Some("2026-03-30")));
    let (s, r) = patch(&h, id, json!({"finished": "2026-04-21"}));
    assert_eq!((s, r["finished"].as_str()), (200, Some("2026-04-21")));
    let saved = &get_book(&h, b)["readings"][0];
    assert_eq!((saved["started"].as_str(), saved["finished"].as_str()), (Some("2026-03-30"), Some("2026-04-21")));
}

// AC-0002-20
#[test]
fn ac_0002_20_cannot_clear_finished() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", Some("2026-04-20")).1["id"].as_i64().unwrap();
    for v in [Value::Null, json!("")] {
        let (s, e) = patch(&h, id, json!({ "finished": v }));
        assert_eq!(s, 400);
        assert_eq!(e["error"], "読み終えた日を空に戻すことはできません");
    }
    assert_eq!(get_book(&h, b)["readings"][0]["finished"], "2026-04-20");
}

// AC-0002-21
#[test]
fn ac_0002_21_corrections_keep_order() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", Some("2026-04-20")).1["id"].as_i64().unwrap();
    for body in [json!({"started": "2026-04-25"}), json!({"finished": "2026-03-31"})] {
        let (s, e) = patch(&h, id, body);
        assert_eq!(s, 400);
        assert_eq!(e["error"], "読み終えた日は読み始めた日以降にしてください");
    }
    let r = &get_book(&h, b)["readings"][0];
    assert_eq!((r["started"].as_str(), r["finished"].as_str()), (Some("2026-04-01"), Some("2026-04-20")));
}

// AC-0002-22
#[test]
fn ac_0002_22_no_future_dates_on_correction() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", Some("2026-04-20")).1["id"].as_i64().unwrap();
    for body in [json!({"started": "2026-06-16"}), json!({"finished": "2026-06-16"})] {
        let (s, e) = patch(&h, id, body);
        assert_eq!(s, 400);
        assert_eq!(e["error"], "日付は今日以前にしてください");
    }
    let r = &get_book(&h, b)["readings"][0];
    assert_eq!((r["started"].as_str(), r["finished"].as_str()), (Some("2026-04-01"), Some("2026-04-20")));
}

// AC-0002-23
#[test]
fn ac_0002_23_patch_missing_reading() {
    let (h, _d) = handler();
    assert_eq!(patch(&h, 999, json!({"finished": "2026-04-20"})).0, 404);
}

// AC-0002-24
#[test]
fn ac_0002_24_reading_cannot_be_deleted() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", None).1["id"].as_i64().unwrap();
    let (s, _) = call(&h, "DELETE", &format!("/api/readings/{}", id), Value::Null);
    assert!(s == 404 || s == 405);
    assert_eq!(get_book(&h, b)["readings"].as_array().unwrap().len(), 1);
}

// AC-0002-25
#[test]
fn ac_0002_25_record_note_even_while_reading() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", None).1["id"].as_i64().unwrap();
    let (s, n) = note(&h, id, "複利は時間が味方");
    assert_eq!(s, 201);
    assert_eq!(n["reading_id"], id);
    assert_eq!(n["text"], "複利は時間が味方");
    assert!(n["id"].is_i64());
    assert_eq!(get_book(&h, b)["readings"][0]["notes"][0]["text"], "複利は時間が味方");
}

// AC-0002-27
#[test]
fn ac_0002_27_empty_note() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let id = reading(&h, b, "2026-04-01", None).1["id"].as_i64().unwrap();
    for t in ["", "  "] {
        let (s, e) = note(&h, id, t);
        assert_eq!(s, 400);
        assert_eq!(e["error"], "学んだことを入力してください");
    }
    assert_eq!(get_book(&h, b)["readings"][0]["notes"].as_array().unwrap().len(), 0);
}

// AC-0002-28
#[test]
fn ac_0002_28_note_for_missing_reading() {
    let (h, _d) = handler();
    assert_eq!(note(&h, 999, "x").0, 404);
}

// AC-0002-29
#[test]
fn ac_0002_29_note_cannot_be_changed_or_deleted() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let r = reading(&h, b, "2026-04-01", None).1["id"].as_i64().unwrap();
    let n = note(&h, r, "x").1["id"].as_i64().unwrap();
    for m in ["PUT", "PATCH", "DELETE"] {
        let (s, _) = call(&h, m, &format!("/api/notes/{}", n), json!({"text": "y"}));
        assert!(s == 404 || s == 405, "{} {}", m, s);
    }
    let notes = &get_book(&h, b)["readings"][0]["notes"];
    assert_eq!(notes.as_array().unwrap().len(), 1);
    assert_eq!((notes[0]["text"].as_str(), notes[0]["id"].as_i64()), (Some("x"), Some(n)));
}

// AC-0002-30：新しいものから先に登録する。買った記録 2 件と読んだ記録 2 件が同じ日付。
// 読んだ記録は 2 件とも、学んだこと 2 件付き。
#[test]
fn ac_0002_30_history_is_oldest_first() {
    let (h, _d) = handler();
    let b = new_book(&h);
    let p_new = purchase(&h, b, "2026-05-01", "新", json!(1)).1["id"].as_i64().unwrap();
    let p_old_a = purchase(&h, b, "2026-01-01", "古 A", json!(1)).1["id"].as_i64().unwrap();
    let p_old_b = purchase(&h, b, "2026-01-01", "古 B", json!(1)).1["id"].as_i64().unwrap();
    // 同じ読み始めた日の 2 件（登録の順に id が増える）と、それより古い 1 件
    let r_same_1 = reading(&h, b, "2026-05-01", Some("2026-05-02")).1["id"].as_i64().unwrap();
    let r_old = reading(&h, b, "2026-01-01", Some("2026-01-02")).1["id"].as_i64().unwrap();
    let r_same_2 = reading(&h, b, "2026-05-01", Some("2026-05-03")).1["id"].as_i64().unwrap();
    for (r, label) in [(r_old, "古"), (r_same_1, "新 1"), (r_same_2, "新 2")] {
        note(&h, r, &format!("{} 一つ目", label));
        note(&h, r, &format!("{} 二つ目", label));
    }
    let v = get_book(&h, b);
    let ids = |key: &str| -> Vec<i64> { v[key].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect() };
    assert_eq!(ids("purchases"), [p_old_a, p_old_b, p_new]);
    assert_eq!(ids("readings"), [r_old, r_same_1, r_same_2]);
    let notes = |i: usize| -> Vec<String> {
        v["readings"][i]["notes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(notes(0), ["古 一つ目", "古 二つ目"]);
    assert_eq!(notes(1), ["新 1 一つ目", "新 1 二つ目"]);
    assert_eq!(notes(2), ["新 2 一つ目", "新 2 二つ目"]);
}
