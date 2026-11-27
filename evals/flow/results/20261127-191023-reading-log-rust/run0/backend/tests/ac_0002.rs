//! FEAT-0002 買った記録（API の受入基準）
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
    let path = std::env::temp_dir().join(format!("readinglog-ac0002-{}-{}.db", std::process::id(), n));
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
    fn buy(&self, id: i64, body: Value) -> (u16, Value) {
        self.call("POST", &format!("/api/books/{id}/purchases"), body)
    }
    fn purchases(&self, id: i64) -> Vec<Value> {
        self.call("GET", &format!("/api/books/{id}"), Value::Null).1["purchases"].as_array().unwrap().clone()
    }
}

// AC-0002-01
#[test]
fn ac_0002_01_record_a_purchase() {
    let f = fx();
    let id = f.book();
    let (s, p) = f.buy(id, json!({"date": "2026-03-05", "place": "神保町の書店", "price": 1500}));
    assert_eq!(s, 201);
    assert!(p["id"].is_i64());
    assert_eq!(p["book_id"], id);
    assert_eq!(p["date"], "2026-03-05");
    assert_eq!(p["place"], "神保町の書店");
    assert_eq!(p["price"], 1500);
    let list = f.purchases(id);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0], p);
}

// AC-0002-02
#[test]
fn ac_0002_02_place_is_optional() {
    let f = fx();
    let id = f.book();
    let (s, p) = f.buy(id, json!({"date": "2026-03-05", "price": 0}));
    assert_eq!(s, 201);
    assert!(p["place"].is_null());
    assert_eq!(p["price"], 0);
}

// AC-0002-03
#[test]
fn ac_0002_03_same_purchase_twice_makes_two_records() {
    let f = fx();
    let id = f.book();
    let body = json!({"date": "2026-03-01", "place": "店", "price": 800});
    let (_, a) = f.buy(id, body.clone());
    let (s, b) = f.buy(id, body);
    assert_eq!(s, 201);
    assert_ne!(a["id"], b["id"]);
    assert_eq!(f.purchases(id).len(), 2);
}

// AC-0002-04
#[test]
fn ac_0002_04_invalid_date() {
    let f = fx();
    let id = f.book();
    let bad = [
        (json!({"price": 100}), "買った日を入力してください"),
        (json!({"date": "2026/03/05", "price": 100}), "買った日は 1000-01-01 から今日までの日付で入力してください"),
        (json!({"date": "2026-02-30", "price": 100}), "買った日は 1000-01-01 から今日までの日付で入力してください"),
        (json!({"date": "2999-01-01", "price": 100}), "買った日は 1000-01-01 から今日までの日付で入力してください"),
        (json!({"date": "0999-12-31", "price": 100}), "買った日は 1000-01-01 から今日までの日付で入力してください"),
        (json!({"date": "2026-03-06", "price": 100}), "買った日は 1000-01-01 から今日までの日付で入力してください"),
    ];
    for (body, msg) in bad {
        let (s, v) = f.buy(id, body);
        assert_eq!(s, 400);
        assert_eq!(v["error"], msg);
    }
    assert_eq!(f.purchases(id).len(), 0);
    assert_eq!(f.buy(id, json!({"date": "1000-01-01", "price": 1})).0, 201);
    assert_eq!(f.buy(id, json!({"date": "2026-03-05", "price": 1})).0, 201);
    assert_eq!(f.purchases(id).len(), 2);
}

// AC-0002-05
#[test]
fn ac_0002_05_invalid_price() {
    let f = fx();
    let id = f.book();
    let msg = "価格は 0 円以上の整数で入力してください";
    for price in [json!(null), json!(-1), json!(1500.5), json!("千円")] {
        let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": price}));
        assert_eq!(s, 400, "price = {price}");
        assert_eq!(v["error"], msg);
    }
    let (s, v) = f.buy(id, json!({"date": "2026-03-05"}));
    assert_eq!(s, 400);
    assert_eq!(v["error"], msg);
    let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": 100000001}));
    assert_eq!(s, 400);
    assert_eq!(v["error"], "価格は 1 億円以下で入力してください");
    // i64 を超える整数は、1 億円を超えている
    let (s, v) = f.buy(id, serde_json::from_str(r#"{"date": "2026-03-05", "price": 10000000000000000000}"#).unwrap());
    assert_eq!(s, 400);
    assert_eq!(v["error"], "価格は 1 億円以下で入力してください");
    assert_eq!(f.purchases(id).len(), 0);
    assert_eq!(f.buy(id, json!({"date": "2026-03-05", "price": 100000000})).0, 201);
}

// AC-0002-06
#[test]
fn ac_0002_06_unknown_book_is_404() {
    let f = fx();
    let (s, _) = f.buy(999, json!({"date": "2026-03-05", "price": 100}));
    assert_eq!(s, 404);
    // 本が無いときは、入力の誤りより先に 404（判定の順は 404、400、409）
    assert_eq!(f.buy(999, json!({})).0, 404);
}

// AC-0002-11
#[test]
fn ac_0002_11_place_length_and_blank() {
    let f = fx();
    let id = f.book();
    let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": 1, "place": "あ".repeat(201)}));
    assert_eq!(s, 400);
    assert_eq!(v["error"], "場所は 200 字までで入力してください");
    let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": 1, "place": "   "}));
    assert_eq!(s, 201);
    assert!(v["place"].is_null());
    let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": 1, "place": "あ".repeat(200)}));
    assert_eq!(s, 201);
    assert_eq!(v["place"].as_str().unwrap().chars().count(), 200);
}

// AC-0002-12
#[test]
fn ac_0002_12_purchases_cannot_be_changed() {
    let f = fx();
    let id = f.book();
    let (_, p) = f.buy(id, json!({"date": "2026-03-05", "place": "店", "price": 100}));
    let pid = p["id"].as_i64().unwrap();
    for m in ["PUT", "PATCH", "DELETE"] {
        let (s, _) = f.call(m, &format!("/api/books/{id}/purchases/{pid}"), json!({"price": 1}));
        assert_eq!(s, 404);
    }
    assert_eq!(f.purchases(id), vec![p]);
}

// AC-0002-09（買った記録の並び：古い順、同じ日は id の小さい順）
#[test]
fn ac_0002_09_order_in_detail() {
    let f = fx();
    let id = f.book();
    f.buy(id, json!({"date": "2026-03-05", "price": 1}));
    f.buy(id, json!({"date": "2026-01-10", "price": 2}));
    f.buy(id, json!({"date": "2026-01-10", "price": 3}));
    let prices: Vec<i64> = f.purchases(id).iter().map(|p| p["price"].as_i64().unwrap()).collect();
    assert_eq!(prices, vec![2, 3, 1]);
}

// AC-0002-04 AC-0002-11（detail：仕様に無い入力の誤りの文言）
#[test]
fn ac_0002_04_11_other_input_errors() {
    let f = fx();
    let id = f.book();
    let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": 1, "place": 5}));
    assert_eq!(s, 400);
    assert_eq!(v["error"], "場所は文字で入力してください");
    let (s, v) = f.call("POST", &format!("/api/books/{id}/purchases"), Value::Null);
    assert_eq!(s, 400);
    assert_eq!(v["error"], "要求の本文を読み取れません");
    // 前後の空白は取り除いて保存し、字数は取り除いたあとで数える
    let (s, v) = f.buy(id, json!({"date": "2026-03-05", "price": 1, "place": " 神保町 "}));
    assert_eq!(s, 201);
    assert_eq!(v["place"], "神保町");
    assert_eq!(f.purchases(id).len(), 1);
}
