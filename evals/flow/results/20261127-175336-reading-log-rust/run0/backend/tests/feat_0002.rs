//! FEAT-0002 買った記録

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
    let dir = std::env::temp_dir().join(format!("readinglog-f2-{}-{}", name, std::process::id()));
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

fn purchases(e: &Env, id: i64) -> Vec<Value> {
    let (s, v) = call(e, "GET", &format!("/api/books/{id}"), Value::Null);
    assert_eq!(s, 200);
    v["purchases"].as_array().unwrap().clone()
}

// AC-0002-01
#[test]
fn ac_0002_01_record_purchase() {
    let e = env("01");
    let id = register(&e);
    let (s, v) = call(
        &e,
        "POST",
        &format!("/api/books/{id}/purchases"),
        json!({"date": "2026-03-01", "place": "紀伊國屋書店", "price": 1500}),
    );
    assert_eq!(s, 201);
    assert!(v["id"].as_i64().is_some());
    assert_eq!(v["book_id"], id);
    assert_eq!(v["date"], "2026-03-01");
    assert_eq!(v["place"], "紀伊國屋書店");
    assert_eq!(v["price"], 1500);
    assert_eq!(purchases(&e, id), vec![v]);
}

// AC-0002-02
#[test]
fn ac_0002_02_purchases_in_date_order() {
    let e = env("02");
    let id = register(&e);
    let empty = register(&e);
    assert_eq!(purchases(&e, id), Vec::<Value>::new());
    let path = format!("/api/books/{id}/purchases");
    // 買った日が同じなら、記録の古い順（id 順）
    for (date, place) in [("2026-05-01", "b"), ("2026-03-01", "a"), ("2026-03-01", "a2")] {
        let (s, _) = call(&e, "POST", &path, json!({"date": date, "place": place, "price": 1}));
        assert_eq!(s, 201);
    }
    let places: Vec<String> = purchases(&e, id).iter().map(|p| p["place"].as_str().unwrap().to_string()).collect();
    assert_eq!(places, vec!["a", "a2", "b"]);
    assert_eq!(purchases(&e, empty), Vec::<Value>::new());
}

// AC-0002-03
#[test]
fn ac_0002_03_zero_yen_is_accepted() {
    let e = env("03");
    let id = register(&e);
    let (s, v) = call(
        &e,
        "POST",
        &format!("/api/books/{id}/purchases"),
        json!({"date": "2026-03-01", "place": "もらった", "price": 0}),
    );
    assert_eq!(s, 201);
    assert_eq!(v["price"], 0);
    assert_eq!(purchases(&e, id)[0]["price"], 0);
}

// AC-0002-04
#[test]
fn ac_0002_04_reject_invalid_purchase() {
    let e = env("04");
    let id = register(&e);
    let path = format!("/api/books/{id}/purchases");
    let ok = json!({"date": "2026-03-01", "place": "p", "price": 100});
    let with = |k: &str, v: Value| {
        let mut b = ok.clone();
        b[k] = v;
        b
    };
    let without = |k: &str| {
        let mut b = ok.clone();
        b.as_object_mut().unwrap().remove(k);
        b
    };
    let bad = vec![
        with("price", json!(-1)),
        with("price", json!(1500.5)),
        with("price", json!("1500")),
        without("price"),
        with("date", json!("2026-13-40")),
        with("date", json!("2026/03/01")),
        with("date", json!("2026-02-29")),
        with("date", json!(20260301)),
        without("date"),
        without("place"),
        with("place", json!("   ")),
        with("place", json!(5)),
    ];
    for b in bad {
        let (s, _) = call(&e, "POST", &path, b.clone());
        assert_eq!(s, 400, "{b}");
        assert_eq!(purchases(&e, id).len(), 0, "{b}");
    }
    assert_eq!(e.handler.handle("POST", &path, "JSON ではない").0, 400);
    assert_eq!(e.handler.handle("POST", &path, "[]").0, 400);
    assert_eq!(purchases(&e, id), Vec::<Value>::new());
    // うるう日は通る
    let (s, _) = call(&e, "POST", &path, with("date", json!("2028-02-29")));
    assert_eq!(s, 201);
}

// AC-0002-05
#[test]
fn ac_0002_05_missing_book_is_404() {
    let e = env("05");
    let ok = json!({"date": "2026-03-01", "place": "p", "price": 100});
    let (s, _) = call(&e, "POST", "/api/books/999/purchases", ok);
    assert_eq!(s, 404);
    // 本が無く、かつ本文も不正なときは、404 を先にする
    assert_eq!(e.handler.handle("POST", "/api/books/999/purchases", "JSON ではない").0, 404);
    assert_eq!(call(&e, "POST", "/api/books/abc/purchases", json!({})).0, 404);
}

// AC-0002-01（AI が決めた細部：場所は前後の空白を除いて保存する）
#[test]
fn ac_0002_01_place_is_trimmed() {
    let e = env("01b");
    let id = register(&e);
    let (s, v) = call(
        &e,
        "POST",
        &format!("/api/books/{id}/purchases"),
        json!({"date": "2026-03-01", "place": "  店 ", "price": 1}),
    );
    assert_eq!(s, 201);
    assert_eq!(v["place"], "店");
    assert_eq!(purchases(&e, id)[0]["place"], "店");
}
