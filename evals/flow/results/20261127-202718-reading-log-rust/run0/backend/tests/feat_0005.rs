//! FEAT-0005 画面の質と誤りの知らせ方（API の誤りの本文の受入基準）
use readinglog::acceptance::Handler;
use serde_json::{json, Value};
use std::path::PathBuf;

fn handler() -> Handler {
    let p: PathBuf = std::env::temp_dir().join(format!("readinglog-feat0005-{}.sqlite3", std::process::id()));
    let _ = std::fs::remove_file(&p);
    Handler::new(&p).unwrap()
}

// AC-0005-04
#[test]
fn ac_0005_04_error_bodies_are_json_with_a_japanese_message() {
    let h = handler();
    let (s, b) = h.handle("POST", "/api/books", &json!({"title": "t", "author": "a", "isbn": "9780306406157"}).to_string());
    assert_eq!(s, 201);
    let id = serde_json::from_str::<Value>(&b).unwrap()["id"].as_i64().unwrap();
    h.handle("POST", &format!("/api/books/{id}/purchases"), &json!({"date": "2026-03-05", "place": "p", "price": 1}).to_string());
    let requests: Vec<(&str, String, String, u16)> = vec![
        ("POST", "/api/books".into(), "{}".into(), 400),
        ("POST", "/api/books".into(), "壊れた".into(), 400),
        ("POST", "/api/books".into(), json!({"title": "u", "author": "a", "isbn": "0-306-40615-2"}).to_string(), 409),
        ("GET", "/api/books/999".into(), String::new(), 404),
        ("DELETE", "/api/books/999".into(), String::new(), 404),
        ("DELETE", format!("/api/books/{id}"), String::new(), 409),
        ("POST", format!("/api/books/{id}/purchases"), "{}".into(), 400),
        ("POST", "/api/books/999/purchases".into(), "{}".into(), 404),
        ("POST", format!("/api/books/{id}/readings"), "{}".into(), 400),
        ("POST", "/api/readings/999/notes".into(), "{}".into(), 404),
        ("GET", "/api/stats/yearly?year=abc".into(), String::new(), 400),
        ("POST", "/api/books".into(), json!({"title": "t", "author": "a", "isbn": "9780306406158"}).to_string(), 400),
        ("POST", "/api/books".into(), json!({"title": "t", "author": "a", "isbn": "12345"}).to_string(), 400),
        ("POST", format!("/api/books/{id}/readings"), json!({"started": "2026-04-10", "finished": "2026-04-09"}).to_string(), 400),
        ("POST", format!("/api/books/{id}/purchases"), json!({"date": "2026-02-30", "place": "p", "price": 1}).to_string(), 400),
        ("GET", "/api/unknown".into(), String::new(), 404),
        ("PUT", "/api/books".into(), String::new(), 405),
    ];
    for (method, path, body, expected) in requests {
        let (s, text) = h.handle(method, &path, &body);
        assert_eq!(s, expected, "{method} {path}");
        let v: Value = serde_json::from_str(&text).unwrap_or_else(|_| panic!("JSON ではない: {method} {path}: {text}"));
        let message = v["error"].as_str().unwrap_or_else(|| panic!("error が無い: {method} {path}"));
        assert!(message.chars().any(|c| !c.is_ascii()), "日本語でない: {message}");
        // 英語の文（英単語が 2 語以上続く）が混じらない。ISBN・JSON・YYYY-MM-DD などの略語や書式は許す
        let words: Vec<&str> = message.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() >= 4).collect();
        let english = words.iter().filter(|w| !["ISBN", "JSON", "YYYY"].contains(w)).count();
        assert_eq!(english, 0, "英語が混じっている: {message}");
        for english in ["Bad Request", "Not Found", "Conflict", "Internal Server Error"] {
            assert!(!message.contains(english), "{message}");
        }
    }
}
