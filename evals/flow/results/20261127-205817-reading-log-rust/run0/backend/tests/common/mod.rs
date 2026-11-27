#![allow(dead_code)]
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Dir(PathBuf);
impl Dir {
    pub fn new() -> Dir {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("readinglog-test-{}-{}-{}", std::process::id(), n, seq));
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 今日を 2026-06-15 に固定した API の入口。
pub fn handler() -> (Handler, Dir) {
    let dir = Dir::new();
    let h = Handler::with_today(&dir.path().join("t.sqlite"), "2026-06-15").unwrap();
    (h, dir)
}

pub fn call(h: &Handler, method: &str, path: &str, body: Value) -> (u16, Value) {
    let text = if body.is_null() { String::new() } else { body.to_string() };
    let (s, b) = h.handle(method, path, &text);
    (s, if b.is_empty() { Value::Null } else { serde_json::from_str(&b).unwrap() })
}

pub fn new_book(h: &Handler) -> i64 {
    call(h, "POST", "/api/books", json!({"title": "本", "author": "著者"})).1["id"].as_i64().unwrap()
}

pub fn purchase(h: &Handler, book: i64, date: &str, place: &str, price: Value) -> (u16, Value) {
    call(h, "POST", &format!("/api/books/{}/purchases", book), json!({"date": date, "place": place, "price": price}))
}

pub fn reading(h: &Handler, book: i64, started: &str, finished: Option<&str>) -> (u16, Value) {
    let mut body = json!({ "started": started });
    if let Some(f) = finished {
        body["finished"] = json!(f);
    }
    call(h, "POST", &format!("/api/books/{}/readings", book), body)
}

pub fn note(h: &Handler, reading: i64, text: &str) -> (u16, Value) {
    call(h, "POST", &format!("/api/readings/{}/notes", reading), json!({ "text": text }))
}

pub fn get_book(h: &Handler, id: i64) -> Value {
    call(h, "GET", &format!("/api/books/{}", id), Value::Null).1
}
