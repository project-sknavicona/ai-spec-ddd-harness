//! FEAT-0006 HTTP のサーバー

use readinglog::server::{open, serve, Config, Entrance, Options};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("readinglog-f6-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn start_with(entrance: Entrance, timeout: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || serve(listener, entrance, Options { read_timeout: timeout }));
    addr
}

/// 本物の入口で待ち受けさせる。
fn start_real(dir: &Dir) -> String {
    let config = Config { addr: "127.0.0.1:0".to_string(), db_path: dir.0.join("test.db") };
    let (listener, entrance) = open(&config).unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || serve(listener, entrance, Options { read_timeout: Duration::from_secs(5) }));
    addr
}

struct Reply {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Reply {
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().skip(1).find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.eq_ignore_ascii_case(name)).then(|| v.trim().to_string())
        })
    }
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

fn read_reply(mut s: TcpStream) -> Reply {
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut raw = Vec::new();
    let _ = s.read_to_end(&mut raw);
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("応答が無い");
    let head = String::from_utf8(raw[..split].to_vec()).unwrap();
    let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
    Reply { status, head, body: raw[split + 4..].to_vec() }
}

/// 生の要求を送り、応答を読む。
fn raw(addr: &str, bytes: &[u8], half_close: bool) -> Reply {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(bytes).unwrap();
    if half_close {
        s.shutdown(Shutdown::Write).unwrap();
    }
    read_reply(s)
}

fn request(addr: &str, method: &str, path: &str, body: &str) -> Reply {
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    raw(addr, req.as_bytes(), false)
}

// AC-0006-01
#[test]
fn ac_0006_01_real_entrance_over_http() {
    let dir = temp_dir("01");
    let addr = start_real(&dir);
    let r = request(&addr, "POST", "/api/books", &json!({"title": "T", "author": "A"}).to_string());
    assert_eq!(r.status, 201);
    let book = r.json();
    assert_eq!(book["title"], "T");
    let r = request(&addr, "GET", "/api/books", "");
    assert_eq!(r.status, 200);
    assert_eq!(r.json(), json!([book.clone()]));
    assert!(book["id"].as_i64().is_some());
    assert_eq!(book["author"], "A");
    assert!(book["isbn"].is_null());
}

// AC-0006-02
#[test]
fn ac_0006_02_status_codes_pass_through() {
    let dir = temp_dir("02");
    let addr = start_real(&dir);
    let mk = |t: &str| request(&addr, "POST", "/api/books", &json!({"title": t, "author": "A"}).to_string()).json()["id"].as_i64().unwrap();
    let plain = mk("plain");
    let bought = mk("bought");
    let r = request(
        &addr,
        "POST",
        &format!("/api/books/{bought}/purchases"),
        &json!({"date": "2026-03-01", "place": "p", "price": 1}).to_string(),
    );
    assert_eq!(r.status, 201);
    let r = request(&addr, "DELETE", &format!("/api/books/{plain}"), "");
    assert_eq!(r.status, 204);
    assert!(r.body.is_empty());
    assert_eq!(request(&addr, "GET", &format!("/api/books/{plain}"), "").status, 404);
    assert_eq!(request(&addr, "DELETE", &format!("/api/books/{bought}"), "").status, 409);
}

const MAX_HEADER_FOR_TEST: usize = 16 * 1024;

type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

fn stub() -> (Entrance, Seen) {
    let seen: Seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    let entrance: Entrance = Arc::new(move |m: &str, p: &str, b: &str| {
        s2.lock().unwrap().push((m.to_string(), p.to_string(), b.to_string()));
        if m == "OPTIONS" {
            (405, "{\"error\":\"メソッド\"}".to_string())
        } else if p.ends_with("/unprocessable") {
            (422, "{\"error\":\"だめ\"}".to_string())
        } else if p.ends_with("/empty") {
            (200, String::new())
        } else {
            (200, "{\"ok\":true}".to_string())
        }
    });
    (entrance, seen)
}

// AC-0006-03
#[test]
fn ac_0006_03_request_is_passed_unchanged() {
    let (entrance, seen) = stub();
    let addr = start_with(entrance, Duration::from_secs(5));
    let last = |seen: &Seen| seen.lock().unwrap().last().cloned().unwrap();
    let call = |m: &str, p: &str, b: &str| (m.to_string(), p.to_string(), b.to_string());

    let r = raw(&addr, b"OPTIONS /api/books?x=1 HTTP/1.1\r\nHost: x\r\n\r\n", false);
    assert_eq!(last(&seen), call("OPTIONS", "/api/books?x=1", ""));
    assert_eq!(r.status, 405);
    assert_eq!(r.json(), json!({"error": "メソッド"}));
    assert_eq!(r.header("Content-Type").as_deref(), Some("application/json; charset=utf-8"));
    assert_eq!(r.header("Content-Length"), Some(r.body.len().to_string()));

    let r = raw(&addr, "GET /本 HTTP/1.1\r\nHost: x\r\n\r\n".as_bytes(), false);
    assert_eq!(last(&seen), call("GET", "/本", ""));
    assert_eq!((r.status, r.json()), (200, json!({"ok": true})));

    let r = raw(&addr, b"GET /api/books/%E6%9C%AC HTTP/1.1\r\nHost: x\r\n\r\n", false);
    assert_eq!(last(&seen), call("GET", "/api/books/%E6%9C%AC", ""));
    assert_eq!((r.status, r.json()), (200, json!({"ok": true})));

    let r = request(&addr, "POST", "/api/unprocessable", "本文です");
    assert_eq!(last(&seen), call("POST", "/api/unprocessable", "本文です"));
    assert_eq!(r.status, 422);
    assert_eq!(r.json(), json!({"error": "だめ"}));
    assert_eq!(r.header("Content-Length"), Some(r.body.len().to_string()));

    let r = request(&addr, "POST", "/api/empty", "");
    assert_eq!(last(&seen), call("POST", "/api/empty", ""));
    assert_eq!(r.status, 200);
    assert!(r.body.is_empty());
    assert_eq!(r.header("Content-Length").as_deref(), Some("0"));
    assert_eq!(seen.lock().unwrap().len(), 5);
}

// AC-0006-04
#[test]
fn ac_0006_04_response_headers() {
    let dir = temp_dir("04");
    let addr = start_real(&dir);
    let r = request(&addr, "POST", "/api/books", &json!({"title": "吾輩は猫である", "author": "A"}).to_string());
    assert_eq!(r.status, 201);
    assert_eq!(r.header("Content-Type").as_deref(), Some("application/json; charset=utf-8"));
    assert_eq!(r.header("Content-Length"), Some(r.body.len().to_string()));
    assert_eq!(r.json()["title"], "吾輩は猫である");
    let id = r.json()["id"].as_i64().unwrap();
    let r = request(&addr, "DELETE", &format!("/api/books/{id}"), "");
    assert_eq!(r.status, 204);
    assert!(r.body.is_empty());
    assert!(r.header("Content-Length").is_none());
    // サーバー自身が返す 400
    let r = raw(&addr, b"\r\n\r\n", false);
    assert_eq!(r.status, 400);
    assert_eq!(r.header("Content-Type").as_deref(), Some("application/json; charset=utf-8"));
    assert_eq!(r.header("Content-Length"), Some(r.body.len().to_string()));
    assert!(!r.json()["error"].as_str().unwrap().is_empty());
}

// AC-0006-05
#[test]
fn ac_0006_05_malformed_requests_are_400() {
    let (entrance, seen) = stub();
    let addr = start_with(entrance, Duration::from_secs(5));
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("空の要求行", b"\r\nHost: x\r\n\r\n".to_vec()),
        ("バージョン違い", b"GET /api/books HTTP/9.9\r\n\r\n".to_vec()),
        ("要素が足りない", b"GET\r\n\r\n".to_vec()),
        ("コロンの無いヘッダー", b"GET /api/books HTTP/1.1\r\nHost x\r\n\r\n".to_vec()),
        ("Content-Length が文字", b"POST /a HTTP/1.1\r\nContent-Length: abc\r\n\r\n".to_vec()),
        ("Content-Length が負", b"POST /a HTTP/1.1\r\nContent-Length: -1\r\n\r\n".to_vec()),
        ("Content-Length が空", b"POST /a HTTP/1.1\r\nContent-Length: \r\n\r\n".to_vec()),
        ("Content-Length が小数", b"POST /a HTTP/1.1\r\nContent-Length: 1.5\r\n\r\nx".to_vec()),
        ("Content-Length が重複", b"POST /a HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\nx".to_vec()),
        ("chunked", b"POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n".to_vec()),
        (
            "UTF-8 でない本文",
            [b"POST /a HTTP/1.1\r\nContent-Length: 2\r\n\r\n".as_slice(), &[0xff, 0xfe]].concat(),
        ),
        (
            "16 KiB を超えるヘッダー",
            format!("GET /a HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(17 * 1024)).into_bytes(),
        ),
        ("1 MiB を超える Content-Length", b"POST /a HTTP/1.1\r\nContent-Length: 1048577\r\n\r\n".to_vec()),
        ("Transfer-Encoding（大文字小文字違い）", b"POST /a HTTP/1.1\r\ntransfer-ENCODING: chunked\r\n\r\n".to_vec()),
        ("UTF-8 でない path", [b"GET /".as_slice(), &[0xff, 0xfe], b" HTTP/1.1\r\n\r\n"].concat()),
        ("16 KiB を超え、終わりも来ないヘッダー", format!("GET /a HTTP/1.1\r\nX: {}", "a".repeat(17 * 1024)).into_bytes()),
    ];
    for (name, bytes) in cases {
        let r = raw(&addr, &bytes, false);
        assert_eq!(r.status, 400, "{name}");
        assert!(!r.json()["error"].as_str().unwrap().is_empty(), "{name}");
    }
    // 本文が付いたまま 400 になる要求でも、応答は失われない（未読の本文を読み捨ててから閉じる）
    let mut s = TcpStream::connect(&addr).unwrap();
    let _ = s.write_all(b"POST /a HTTP/1.1\r\nContent-Length: 1048577\r\n\r\n");
    let _ = s.write_all(&vec![b'a'; 1_200_000]);
    assert_eq!(read_reply(s).status, 400);
    // 16 KiB ちょうどのヘッダー（終わりまで含めて）は受け付ける
    let line_overhead = "GET /a HTTP/1.1\r\nX: ".len();
    let filler = "a".repeat(MAX_HEADER_FOR_TEST - line_overhead);
    let ok = format!("GET /a HTTP/1.1\r\nX: {filler}\r\n\r\n");
    assert_eq!(raw(&addr, ok.as_bytes(), false).status, 200);
    // 1 MiB ちょうどは受け付ける
    let body = "a".repeat(1024 * 1024);
    assert_eq!(request(&addr, "POST", "/ok", &body).status, 200);
    // 400 の要求は、入口に渡されない（受け付けた 2 件だけ）
    assert_eq!(seen.lock().unwrap().len(), 2);
}

// AC-0006-06
#[test]
fn ac_0006_06_truncated_body_is_400_and_server_keeps_running() {
    let dir = temp_dir("06");
    let addr = start_real(&dir);
    let r = raw(&addr, b"POST /api/books HTTP/1.1\r\nContent-Length: 50\r\n\r\n{\"title\"", true);
    assert_eq!(r.status, 400);
    assert_eq!(request(&addr, "GET", "/api/books", "").status, 200);
}

// AC-0006-07
#[test]
fn ac_0006_07_stalled_connection_does_not_block_others() {
    let dir = temp_dir("07");
    let config = Config { addr: "127.0.0.1:0".to_string(), db_path: dir.0.join("test.db") };
    let (listener, entrance) = open(&config).unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || serve(listener, entrance, Options { read_timeout: Duration::from_millis(300) }));

    let started = Instant::now();
    let mut stalled = TcpStream::connect(&addr).unwrap();
    stalled.write_all(b"GET /api/b").unwrap();
    let r = request(&addr, "GET", "/api/books", "");
    assert_eq!(r.status, 200);
    // 時間ではなく状態で確かめる：別の接続が済んだ時点で、止まった接続はまだ何も受け取っていない
    stalled.set_nonblocking(true).unwrap();
    let mut probe = [0u8; 1];
    let peeked = stalled.peek(&mut probe);
    assert!(
        matches!(&peeked, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "止まった接続が先に閉じられた：{peeked:?}"
    );
    stalled.set_nonblocking(false).unwrap();
    let r = read_reply(stalled);
    assert_eq!(r.status, 400);
    assert!(!r.json()["error"].as_str().unwrap().is_empty());
    assert!(started.elapsed() >= Duration::from_millis(300), "期限より前に 400 が返った");
}

// AC-0006-08
#[test]
fn ac_0006_08_default_config() {
    for env in [None, Some("")] {
        let c = Config::from_env(|k| {
            assert_eq!(k, "READINGLOG_DB");
            env.map(|s: &str| s.to_string())
        });
        assert_eq!(c.addr, "127.0.0.1:8080");
        assert_eq!(c.db_path, std::path::PathBuf::from("readinglog.db"));
    }
}

// AC-0006-09
#[test]
fn ac_0006_09_db_from_environment() {
    let c = Config::from_env(|k| (k == "READINGLOG_DB").then(|| "/tmp/x.db".to_string()));
    assert_eq!(c.addr, "127.0.0.1:8080");
    assert_eq!(c.db_path, std::path::PathBuf::from("/tmp/x.db"));
}

// AC-0006-10
#[test]
fn ac_0006_10_open_fails_with_reason() {
    let dir = temp_dir("10");
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config { addr: busy.local_addr().unwrap().to_string(), db_path: dir.0.join("test.db") };
    let err = open(&config).err().expect("使用中の場所で開けてはならない");
    assert!(!err.is_empty());
    let config = Config { addr: "127.0.0.1:0".to_string(), db_path: dir.0.join("no-such-dir").join("x.db") };
    let err = open(&config).err().expect("開けない DB で開けてはならない");
    assert!(!err.is_empty());
}

// AC-0006-11
#[test]
fn ac_0006_11_binary_exits_with_1_when_db_cannot_be_opened() {
    let dir = temp_dir("11");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_readinglog"))
        .env("READINGLOG_DB", dir.0.join("no-such-dir").join("x.db"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&out.stderr).trim().is_empty());
}

// AC-0006-11（DB を先に開く：使用中の場所と開けない DB が重なったら、DB の失敗が先に返る）
#[test]
fn ac_0006_11_db_is_opened_before_binding() {
    let dir = temp_dir("11b");
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config {
        addr: busy.local_addr().unwrap().to_string(),
        db_path: dir.0.join("no-such-dir").join("x.db"),
    };
    let err = open(&config).err().unwrap();
    assert!(err.contains("DB"), "{err}");
}
