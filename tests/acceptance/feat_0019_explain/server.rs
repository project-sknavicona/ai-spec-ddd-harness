//! 資料のサーバー：待ち受け、URL ごとの応答、案件を読み直すこと、案件を変えないこと。

use std::net::TcpListener;

use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::outcome::{AcceptanceResult, TestOutcome};
use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::infrastructure::receipt_files;
use sdh::foundation::domain::digest::sha256_hex;
use sdh::foundation::infrastructure::git;

use super::export::{ZIP, exported};
use super::pages::{has, text};
use super::running::*;
use crate::support::confirming::Confirming;
use crate::support::spec_project::real_ids;
use crate::support::{Workspace, run_sdh};

const FIELD: &str = "spec/field.yaml";
const STORY: &str = "spec/stories/STORY-0001.yaml";

#[test]
fn ac_0019_01_next_port_is_used() {
    // ほかのプログラムが先に使っていても、使用中であることは同じ
    let _used = TcpListener::bind("0.0.0.0:8765");
    // 8766 もほかのプログラムが使っていれば、その次になる
    let expected = (8766..8775).find(|port| TcpListener::bind(("0.0.0.0", *port)).is_ok()).unwrap();
    let c = whole();
    let tools = only_git().with("xdg-open", "").with("wslview", "");
    let server = Server::start_exactly(&c.0, tools, &["--no-open", "--url", NO_VOICEVOX]);
    println!("実際: ポート={}", server.port);
    assert_eq!(server.port, expected);
    let (own, lan) = server.shown.split_once('\n').unwrap();
    assert!(own.starts_with(&format!("http://127.0.0.1:{expected}/ ")));
    let address = lan.split_once("http://").unwrap().1.split_once(&format!(":{expected}/")).unwrap().0;
    println!("実際: LAN のアドレス={address}");
    assert!(address == "<この PC のアドレス>" || address.parse::<std::net::IpAddr>().is_ok_and(|ip| !ip.is_loopback()));
    assert_eq!(server.get("/").status, 200);
    assert_eq!(calls(&server.tools), Vec::<String>::new());
}

#[test]
fn ac_0019_02_ten_ports_are_tried() {
    let (first, _used) = ten_used_ports();
    let out = explain(&whole().0, &["--no-open", "--port", &first.to_string()]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("待ち受けられません") && out.stderr.contains(&format!("{first} から 10 個")));
}

#[test]
fn ac_0019_03_runs_without_browser() {
    let c = whole();
    let mut server = Server::start_with(&c.0, only_git(), &["--url", NO_VOICEVOX]);
    assert_eq!(server.get("/").status, 200);
    assert!(server.is_running());
}

#[test]
fn ac_0019_04_refuses_wrong_use() {
    let out = explain(&Workspace::empty(), &["--no-open"]);
    assert!(out.stderr.contains("spec/ がありません"));
    assert_eq!((out.code, out.stdout.as_str()), (2, ""));
    let c = whole();
    for args in [vec!["--no-open", "field"], vec!["--no-open", "--url", "https://127.0.0.1"]] {
        let out = explain(&c.0, &args);
        assert_eq!((out.code, out.stdout.as_str()), (2, ""));
    }
}

#[test]
fn ac_0019_05_methods() {
    let c = whole();
    let server = Server::start(&c.0);
    let [get, head, post] = ["GET", "HEAD", "POST"].map(|method| server.request(method, "/"));
    assert_eq!([get.status, head.status, post.status], [200, 200, 405]);
    assert!(!get.body.is_empty() && head.body.is_empty());
    assert_eq!(post.text(), "GET だけを受け付けます");
    for reply in [get, head, post] {
        println!("実際: 見出し={}", reply.head);
        assert!(reply.head.contains("\r\nCache-Control: no-store"));
    }
}

#[test]
fn ac_0019_06_every_page_opens() {
    let c = whole();
    let server = Server::start(&c.0);
    let pages = [
        "/", "/st/", "/st/STORY-0001", "/spec/", "/demo/", "/j/", "/b/field", "/b/change%3ACHG-0001", "/s/model", "/d/feature/", "/d/feature/*", "/r/strategy",
        "/c/field", "/a/ADR-0001", "/m/", "/v/", "/search.js", "/spec/?x=1",
    ];
    for page in pages {
        assert_eq!(server.get(page).status, 200, "{page}");
    }
    assert!(server.page("/b/field") == server.page("/j/"));
    let search = server.get("/search.js");
    assert!(search.head.contains("\r\nContent-Type: text/javascript"));
    assert!(search.text().starts_with("window.SDH_INDEX="));
}

#[test]
fn ac_0019_07_unknown_pages() {
    let c = whole();
    let server = Server::start(&c.0);
    for page in ["/st/STORY-9999", "/b/change:CHG-9999", "/s/none", "/d/feature/none", "/none", "/audio/xyz.wav"] {
        assert_eq!(server.get(page).status, 404, "{page}");
    }
}

#[test]
fn ac_0019_08_only_shown_files_of_demo() {
    let c = whole();
    c.0.write("demo/product.html", "<p>デモ</p>").write("demo/product.yaml", "x: 1\n").write("demo/assets/a.png", "PNG").write("secret.html", "秘密");
    let server = Server::start(&c.0);
    assert_eq!(server.page("/demo/product.html"), "<p>デモ</p>");
    assert_eq!(server.page("/demo/assets/a.png"), "PNG");
    for hidden in ["/demo/product.yaml", "/demo/../secret.html", "/demo/%2e%2e/secret.html", "/demo//etc/hosts", "/demo/none.html"] {
        let reply = server.get(hidden);
        assert_eq!((reply.status, reply.text().as_str()), (404, "ありません"), "{hidden}");
    }
    for (extension, status) in ["html", "mp3", "wav", "png", "jpg", "jpeg", "gif", "webp", "svg"].map(|e| (e, 200)).into_iter().chain(["txt", "js", "json", "yml"].map(|e| (e, 404))) {
        c.0.write(&format!("demo/assets/f.{extension}"), "x");
        assert_eq!(server.get(&format!("/demo/assets/f.{extension}")).status, status, "{extension}");
    }
}

/// 0.9.19 と同じ動き：シンボリックリンクは、案件の外を指していても、指す先を返す。返すかは、リンクの名前だけで決まる。
#[test]
fn links_are_followed_like_0_9_19() {
    use std::os::unix::fs::symlink;
    let c = whole();
    let outside = Workspace::empty();
    outside.write("a.png", "外の画像");
    c.0.write("demo/assets/.keep", "").write(".sdh/explain/audio/.keep", "");
    for link in ["demo/assets/a.png", "demo/assets/a.yaml", ".sdh/explain/audio/0123456789abcdef.wav"] {
        symlink(outside.join("a.png"), c.0.join(link)).unwrap();
    }
    let server = Server::start(&c.0);
    assert_eq!(server.page("/demo/assets/a.png"), "外の画像");
    assert_eq!(server.page("/audio/0123456789abcdef.wav"), "外の画像");
    assert_eq!(server.get("/demo/assets/a.yaml").status, 404);

    assert_eq!(explain(&c.0, &["--export", "--no-voice"]).code, 0);
    let files = exported(&c.0, ZIP);
    assert_eq!(files["資料/demo/assets/a.png"], "外の画像".as_bytes());
    assert!(!files.contains_key("資料/demo/assets/a.yaml"));
}

#[test]
fn ac_0019_09_rewritten_story_is_shown() {
    let c = Confirming::new(&whole_project().replacing(STORY, "title: 延滞", "title: 期限切れ"));
    let server = Server::start(&c.0);
    assert!(has(&server.page("/st/"), "期限切れ</h2>"));
    c.replace(STORY, "title: 期限切れ", "title: 督促の一覧");
    let page = server.page("/st/");
    assert!(has(&page, "督促の一覧</h2>"));
    assert!(!has(&page, "期限切れ</h2>"));
}

#[test]
fn ac_0019_10_broken() {
    let c = whole();
    let mut server = Server::start(&c.0);
    let time = regex::Regex::new(r"\d{4}-\d\d-\d\d[T ]\d\d:\d\d(:\d\d)?").unwrap();
    let without_time = |page: String| time.replace_all(&page, "").into_owned();
    let before = without_time(server.page("/spec/"));
    let original = c.0.read(FIELD);
    c.0.write(FIELD, "contexts: [\n");
    let broken = server.get("/spec/");
    println!("実際: 読めないときの状態コード={}", broken.status);
    assert_eq!(broken.status, 200);
    let broken = text(&broken.text());
    let list = broken.split_once("業務を 1 つに区切って作っています：").map_or("", |(_, rest)| rest.split('。').next().unwrap());
    println!("実際: コンテキストの一覧={list}");
    assert_eq!(list, "main");
    assert!(!has(&broken, "field.yaml") && !has(&broken, "読めません"));
    c.0.write(FIELD, original);
    let is_restored = without_time(server.page("/spec/")) == before;
    let is_running = server.is_running();
    println!("実際: 元の資料に戻ったか={is_restored}、サーバーが動いているか={is_running}");
    assert!(is_restored && is_running);
}

/// 受入基準とテストの結び付きが無い古い受領証では、今のテストのコードを、受領証ごとに 1 回だけ調べる。
#[test]
fn old_receipt_is_linked_once_while_running() {
    let test = |linked: &str, other: &str| format!("package main\n\nimport \"testing\"\n\n// AC@0001-01-LIST\nfunc {linked}(t *testing.T) {{}}\n\nfunc {other}(t *testing.T) {{}}\n");
    let c = Confirming::new(&whole_project().with("go.mod", "module m\n").with("src/main/list_test.go", &test("TestFirst", "TestSecond")));
    let save = |at: &str| {
        let results = [(AcceptanceId::new(&real_ids("AC@0001-01-LIST")), AcceptanceResult::Pass)].into();
        let tests = ["TestFirst", "TestSecond"].map(|name| (name.to_string(), TestOutcome::Pass)).into();
        receipt_files::save(c.0.path(), &Receipt { commit: git::head(c.0.path()), at: at.into(), results, tests, ..Receipt::default() }).unwrap();
    };
    save("2026-12-22T10:00:00Z");
    let server = Server::start(&c.0);
    let linked = || {
        let page = text(&server.page("/d/verify/*"));
        let found = ["TestFirst", "TestSecond"].map(|name| page.contains(name));
        println!("実際: TestFirst・TestSecond がページにあるか={found:?}");
        found
    };
    assert_eq!(linked(), [true, false]);
    c.0.write("src/main/list_test.go", real_ids(&test("TestSecond", "TestFirst")));
    assert_eq!(linked(), [true, false]);
    save("2026-12-22T11:00:00Z");
    assert_eq!(linked(), [false, true]);
}

#[test]
fn ac_0019_11_nothing_is_changed() {
    let c = whole();
    c.confirmed(&["field", "strategy"]);
    let digests = || {
        let files = c.0.files().into_iter().filter(|path| !path.starts_with(".sdh/explain/"));
        files.map(|path| (sha256_hex(&std::fs::read(c.0.join(&path)).unwrap()), path)).collect::<Vec<_>>()
    };
    let status = || run_sdh(c.0.path(), &["status"], &[]);
    let (files, before) = (digests(), status());
    let server = Server::start(&c.0);
    for page in ["/", "/st/", "/spec/", "/j/", "/s/feature", "/d/feature/*"] {
        server.page(page);
    }
    assert_eq!(explain(&c.0, &["--export", "--no-voice"]).code, 0);
    println!("実際: 調べたファイル={} 件", files.len());
    assert_eq!(digests(), files);
    assert_eq!(status(), before);
}

#[test]
fn ac_0019_12_same_answer_twice() {
    let c = whole();
    let server = Server::start(&c.0);
    for page in ["/s/model", "/d/model/*", "/j/"] {
        assert!(server.get(page) == server.get(page), "{page}");
    }
    let made = regex::Regex::new(r"作成 [0-9T:+Z -]+").unwrap();
    let [first, second] = [(); 2].map(|()| server.page("/spec/"));
    println!("実際: 作成日時={:?}", made.find(&first).map(|found| found.as_str()));
    assert!(made.is_match(&first));
    assert!(made.replace_all(&first, "") == made.replace_all(&second, ""));
}

/// SDH_INDEX の項目の、1 つのキーの値。
fn index_values(js: &str, key: &str) -> Vec<String> {
    let value = regex::Regex::new(&format!(r#""{key}":"((?:[^"\\]|\\.)*)""#)).unwrap();
    value.captures_iter(js).map(|found| found[1].to_string()).collect()
}

#[test]
fn ac_0019_29_search_index() {
    let c = whole();
    let server = Server::start(&c.0);
    let index = server.page("/search.js");
    let texts = [index_values(&index, "l"), index_values(&index, "x")].concat();
    for wanted in ["STORY-0001", "REQ-0001-01-LIST", &format!("AC-{}", "0001-01-LIST"), "督促", "ADR-0001"] {
        let count = texts.iter().filter(|text| text.contains(wanted)).count();
        println!("実際: {wanted} を含む項目={count}");
        assert!(count > 0, "{wanted}");
    }
    let mut places = index_values(&index, "u");
    places.sort();
    places.dedup();
    assert!(places.len() > 10);
    for place in places {
        assert_eq!(server.get(&format!("/{place}")).status, 200, "{place}");
    }
}

#[test]
fn ac_0019_48_no_port_after_the_last() {
    let out = explain(&whole().0, &["--no-open", "--port", "65535"]);
    assert!(out.stderr.contains("待ち受けられません（65535 から 10 個）"));
    assert_eq!((out.code, out.stdout.as_str()), (2, ""));
}

#[test]
fn ac_0019_49_unknown_names() {
    let c = whole();
    let server = Server::start(&c.0);
    assert!(server.page("/b/zzz") == server.page("/j/"));
    let decision = text(&server.page("/a/ADR-9999"));
    assert!(has(&decision, "ADR-9999") && has(&decision, "spec/decisions/ にありません"));
    assert_eq!(server.get("/s/zzz").status, 404);
}
