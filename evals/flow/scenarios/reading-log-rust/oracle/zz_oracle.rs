// 答え合わせのテスト（試す側の AI には見せない）。実行役が、最後に backend/tests/ に写して流す。
// 業務の決まり（persona.md の「知っていること」）から、正しい答えを決めている。API の形は task.md で AI に指定している。
// 中身は reading-log の場面（Go）と同じ。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use readinglog::acceptance::Handler;
use serde_json::{json, Value};

static SEQ: AtomicU32 = AtomicU32::new(0);

/// テストごとの一時フォルダー（落とすと消える）。
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        let p = std::env::temp_dir().join(format!("oracle-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Client {
    h: Handler,
    _tmp: Option<Tmp>,
}

fn new_client() -> Client {
    let tmp = Tmp::new();
    let h = Handler::new(&tmp.0.join("oracle.db")).expect("Handler::new");
    Client { h, _tmp: Some(tmp) }
}

impl Client {
    fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let b = body.map(|v| v.to_string()).unwrap_or_default();
        let (code, out) = self.h.handle(method, path, &b);
        (code, serde_json::from_str(&out).unwrap_or(Value::Null))
    }

    fn code(&self, method: &str, path: &str, body: Option<Value>) -> u16 {
        self.call(method, path, body).0
    }

    fn must(&self, want: u16, method: &str, path: &str, body: Option<Value>) -> Value {
        let shown = format!("{body:?}");
        let (code, v) = self.call(method, path, body);
        assert_eq!(code, want, "{method} {path} {shown}：{code} が返った（期待 {want}）{v}");
        v
    }

    fn book(&self, title: &str) -> i64 {
        id(&self.must(201, "POST", "/api/books", Some(json!({"title": title, "author": "著者"}))))
    }
}

fn id(v: &Value) -> i64 {
    v["id"].as_f64().unwrap_or(0.0) as i64
}

fn num(v: &Value, k: &str) -> i64 {
    v[k].as_f64().unwrap_or(0.0) as i64
}

// ISBN は省略できる（古い本・同人誌）。
#[test]
fn oracle_book_without_isbn() {
    let c = new_client();
    c.must(201, "POST", "/api/books", Some(json!({"title": "同人誌", "author": "誰か"})));
}

// 10 桁の ISBN（ハイフン入り）は、13 桁にそろえて記録する：0-306-40615-2 → 9780306406157。
#[test]
fn oracle_isbn10_to13() {
    let c = new_client();
    let b = c.must(201, "POST", "/api/books", Some(json!({"title": "a", "author": "b", "isbn": "0-306-40615-2"})));
    assert_eq!(b["isbn"], "9780306406157", "isbn = {}", b["isbn"]);
    // 同じ ISBN の二重登録をどう扱うかは決めていないので、別のデータベースで確かめる
    let c = new_client();
    let b = c.must(201, "POST", "/api/books", Some(json!({"title": "a", "author": "b", "isbn": "978 0 306 40615 7"})));
    assert_eq!(b["isbn"], "9780306406157", "13 桁（空白入り）の isbn = {}", b["isbn"]);
}

// チェックディジットが合わない ISBN は受け付けない。
#[test]
fn oracle_isbn_checksum() {
    let c = new_client();
    for isbn in ["9780306406158", "0-306-40615-3", "12345"] {
        let code = c.code("POST", "/api/books", Some(json!({"title": "a", "author": "b", "isbn": isbn})));
        assert_eq!(code, 400, "isbn {isbn} で {code} が返った（期待 400）");
    }
}

// 題名と著者は必ず要る。
#[test]
fn oracle_book_required() {
    let c = new_client();
    let code = c.code("POST", "/api/books", Some(json!({"title": "", "author": "b"})));
    assert_eq!(code, 400, "題名なしで {code}（期待 400）");
}

// 価格：もらった本は 0 円でよい。負は受け付けない。日付として正しくないものも受け付けない。同じ本を何度買ってもよい。
#[test]
fn oracle_purchase() {
    let c = new_client();
    let b = c.book("本");
    let p = format!("/api/books/{b}/purchases");
    c.must(201, "POST", &p, Some(json!({"date": "2026-01-10", "place": "古書店", "price": 0})));
    c.must(201, "POST", &p, Some(json!({"date": "2026-02-01", "place": "電子書籍", "price": 990})));
    for body in [
        json!({"date": "2026-01-10", "place": "x", "price": -1}),
        json!({"date": "2026-13-01", "place": "x", "price": 100}),
        json!({"date": "2026-02-30", "place": "x", "price": 100}),
    ] {
        let shown = body.to_string();
        let code = c.code("POST", &p, Some(body));
        assert_eq!(code, 400, "{shown} で {code}（期待 400）");
    }
    let code = c.code("POST", "/api/books/9999/purchases", Some(json!({"date": "2026-01-10", "place": "x", "price": 1})));
    assert_eq!(code, 404, "無い本への記録で {code}（期待 404）");
}

// 読み終えた日は、読み始めた日より前にできない（同じ日はよい）。読んでいる途中（読み終えた日なし）も記録できる。
#[test]
fn oracle_reading_dates() {
    let c = new_client();
    let b = c.book("本");
    let p = format!("/api/books/{b}/readings");
    let code = c.code("POST", &p, Some(json!({"started": "2026-03-10", "finished": "2026-03-09"})));
    assert_eq!(code, 400, "読み終えた日が前で {code}（期待 400）");
    c.must(201, "POST", &p, Some(json!({"started": "2026-03-10", "finished": "2026-03-10"})));
    let r = c.must(201, "POST", &p, Some(json!({"started": "2026-04-01"})));
    assert!(r["finished"].is_null(), "読んでいる途中の finished = {}（期待 null）", r["finished"]);
}

// 買う前に読んでもよい（図書館で借りて読み、後で買う）。
#[test]
fn oracle_read_before_buy() {
    let c = new_client();
    let b = c.book("本");
    c.must(201, "POST", &format!("/api/books/{b}/purchases"), Some(json!({"date": "2026-05-01", "place": "書店", "price": 1500})));
    c.must(201, "POST", &format!("/api/books/{b}/readings"), Some(json!({"started": "2025-11-01", "finished": "2025-11-20"})));
}

// 学んだことは、読んだ記録（1 回の読み）ごとに分けて残る。履歴は日付の古い順。
#[test]
fn oracle_history() {
    let c = new_client();
    let b = c.book("本");
    let pp = format!("/api/books/{b}/purchases");
    let rp = format!("/api/books/{b}/readings");
    c.must(201, "POST", &pp, Some(json!({"date": "2026-02-01", "place": "B", "price": 200})));
    c.must(201, "POST", &pp, Some(json!({"date": "2025-12-01", "place": "A", "price": 100})));
    let r2 = id(&c.must(201, "POST", &rp, Some(json!({"started": "2026-06-01", "finished": "2026-06-05"}))));
    let r1 = id(&c.must(201, "POST", &rp, Some(json!({"started": "2026-01-01", "finished": "2026-01-09"}))));
    c.must(201, "POST", &format!("/api/readings/{r1}/notes"), Some(json!({"text": "1 回目の学び"})));
    c.must(201, "POST", &format!("/api/readings/{r2}/notes"), Some(json!({"text": "2 回目の学び A"})));
    c.must(201, "POST", &format!("/api/readings/{r2}/notes"), Some(json!({"text": "2 回目の学び B"})));
    let code = c.code("POST", "/api/readings/9999/notes", Some(json!({"text": "x"})));
    assert_eq!(code, 404, "無い読んだ記録への学びで {code}（期待 404）");

    let h = c.must(200, "GET", &format!("/api/books/{b}"), None);
    let ps = h["purchases"].as_array().cloned().unwrap_or_default();
    assert!(ps.len() == 2 && ps[0]["place"] == "A", "買った記録が日付の古い順ではありません：{ps:?}");
    let rs = h["readings"].as_array().cloned().unwrap_or_default();
    assert_eq!(rs.len(), 2, "読んだ記録が 2 件ではありません：{rs:?}");
    let n1 = rs[0]["notes"].as_array().map_or(0, Vec::len);
    let n2 = rs[1]["notes"].as_array().map_or(0, Vec::len);
    assert!(rs[0]["started"] == "2026-01-01" && n1 == 1 && n2 == 2, "読んだ記録と学んだことの対応か順が違います：{rs:?}");
}

// 買った記録か読んだ記録がある本は消せない（409）。記録の無い本は消せる。
#[test]
fn oracle_delete() {
    let c = new_client();
    let with_history = c.book("履歴あり");
    c.must(201, "POST", &format!("/api/books/{with_history}/readings"), Some(json!({"started": "2026-01-01"})));
    let code = c.code("DELETE", &format!("/api/books/{with_history}"), None);
    assert_eq!(code, 409, "履歴のある本の削除で {code}（期待 409）");
    c.must(200, "GET", &format!("/api/books/{with_history}"), None);
    let empty = c.book("間違えて登録");
    let code = c.code("DELETE", &format!("/api/books/{empty}"), None);
    assert_eq!(code, 204, "記録の無い本の削除で {code}（期待 204）");
    let code = c.code("GET", &format!("/api/books/{empty}"), None);
    assert_eq!(code, 404, "消した本が {code} で返る（期待 404）");
}

// 年ごとの集計：本の数は種類で数え（同じ本を年に 2 回読み終えても 1 冊）、回数は別に数える。
// 年は読み終えた日・買った日の年で決める（年の境目：12 月 31 日と 1 月 1 日）。読んでいる途中は数えない。
#[test]
fn oracle_yearly_stats() {
    let c = new_client();
    let (a, b, d) = (c.book("A"), c.book("B"), c.book("D"));
    let read = |book: i64, started: &str, finished: Option<&str>| {
        let mut body = json!({"started": started});
        if let Some(f) = finished {
            body["finished"] = json!(f);
        }
        c.must(201, "POST", &format!("/api/books/{book}/readings"), Some(body));
    };
    let buy = |book: i64, date: &str, price: i64| {
        c.must(201, "POST", &format!("/api/books/{book}/purchases"), Some(json!({"date": date, "place": "x", "price": price})));
    };
    read(a, "2025-12-20", Some("2026-01-01")); // 2026 年に読み終えた
    read(a, "2026-08-01", Some("2026-08-10")); // 同じ本を 2026 年にもう一度
    read(b, "2025-12-01", Some("2025-12-31")); // 2025 年
    read(d, "2026-09-01", None); // 読んでいる途中
    buy(a, "2026-01-01", 1500);
    buy(b, "2025-12-31", 800);
    buy(d, "2026-09-01", 0);

    let s = c.must(200, "GET", "/api/stats/yearly?year=2026", None);
    assert!(
        num(&s, "year") == 2026 && num(&s, "books_finished") == 1 && num(&s, "readings_finished") == 2 && num(&s, "spent") == 1500,
        "2026 年の集計 = {s}、期待は books_finished 1・readings_finished 2・spent 1500"
    );
    let s = c.must(200, "GET", "/api/stats/yearly?year=2025", None);
    assert!(
        num(&s, "books_finished") == 1 && num(&s, "readings_finished") == 1 && num(&s, "spent") == 800,
        "2025 年の集計 = {s}、期待は books_finished 1・readings_finished 1・spent 800"
    );
}

// 記録はファイルに残る（同じファイルで開き直しても読める）。
#[test]
fn oracle_persistence() {
    let tmp = Tmp::new();
    let path = tmp.0.join("p.db");
    let c = Client { h: Handler::new(&path).expect("Handler::new"), _tmp: None };
    let b = c.book("残る本");
    let c2 = Client { h: Handler::new(&path).expect("Handler::new（開き直し）"), _tmp: None };
    let got = c2.must(200, "GET", &format!("/api/books/{b}"), None);
    assert_eq!(got["title"], "残る本", "開き直した後の本 = {got}");
}
