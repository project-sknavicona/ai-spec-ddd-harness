//! FEAT-0009-EXTERNAL の受入テスト：外部の仕様書のコピー、公開するイベント、`sdh external list`。

use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::specification::domain::external_status::{CopyStatus, external_copies};
use sdh::specification::domain::published::Snapshot;

use super::support::spec_project::{CONTEXT_MAP, SpecProject, command, raw_command};
use super::support::Workspace;

const COPY: &str = "spec/external/pay/api.yaml";
const ZEROS: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
/// 相手の約束の項目 1 つ。
const FIELDS: &str = "fields: [{ name: id, type: string }]";
const PLACE: &str = "は、spec/external/ の下に置きます（.. や絶対パスは使えません）";
const AT: &str = "spec/strategic/context-map.yaml:4";

/// コンテキスト main と、外部のシステム pay がある案件。external は 1 行の書き方の中身。
fn with_external(external: &str) -> SpecProject {
    SpecProject::new().with("spec/strategic/context-map.yaml", &format!("{CONTEXT_MAP}  - name: pay\n    external: {{ {external} }}\n"))
}

/// provider・version・snapshot・digest と、正しい uses を持つ外部。
fn external(snapshot: &str, digest: &str) -> String {
    format!("provider: A, version: \"1\", snapshot: '{snapshot}', digest: \"{digest}\", uses: [{{ name: Mail, type: Mail, {FIELDS} }}]")
}

#[test]
fn ac_0009_01_place_of_a_copy() {
    for path in [
        "../outside/api.yaml",
        "/abs/api.yaml",
        "spec/external/",
        "spec/external/../x.yaml",
        "spec/other/x.yaml",
        "spec/external/a\\b.yaml",
        "spec/external//a.yaml",
        "spec/external/./a.yaml",
        "spec/external/a/",
    ] {
        let p = with_external(&external(path, ZEROS));
        p.expect(&[&format!("SPEC-SCHEMA {AT} 外部 \"pay\" の写し {path:?} {PLACE}")]);
        let w = p.on_disk();
        if path == "spec/external/../x.yaml" {
            w.write("spec/x.yaml", "a: 1\n");
            std::fs::create_dir_all(w.join("spec/external")).unwrap();
            assert!(w.path().join(path).exists());
        }
        let spec = sdh::specification::application::load::load(w.path()).unwrap().spec;
        let copies = external_copies(&spec);
        println!("実際: {path}={:?}・{:?}", copies[0].status, copies[0].actual);
        assert_eq!((copies[0].status, copies[0].actual.as_str()), (CopyStatus::InvalidPlace, ""));
    }
}

#[test]
fn ac_0009_02_form_of_a_digest() {
    for digest in ["SHA256:abc".to_string(), format!("sha256:{}", "0".repeat(63)), format!("sha256:{}", "A".repeat(64))] {
        with_external(&external(COPY, &digest))
            .expect(&[&format!("SPEC-SCHEMA {AT} 外部 \"pay\" の digest \"{digest}\" は、sha256:<16 進 64 桁> の形で書きます")]);
    }
}

#[test]
fn ac_0009_03_required_items() {
    let head = format!("provider: A, version: \"1\", snapshot: {COPY}, digest: \"{ZEROS}\"");
    with_external(&head).expect(&[&format!(
        "SPEC-SCHEMA {AT} 外部 \"pay\" に、使う操作・イベント（uses）がありません。何を使うかが無いと、相手の変更の影響を照合できません"
    )]);
    let fields = format!("SPEC-SCHEMA {AT} 外部 \"pay\" の \"Mail\" に、使う項目（fields）がありません");
    let kind = format!("SPEC-SCHEMA {AT} 外部 \"pay\" の \"Mail\" に、翻訳する層の型の名前（type）がありません（EXTERNAL-ACL-FIELDS が照合する）");
    let same = format!("SPEC-ID {AT} 外部 \"pay\" の uses に、\"Mail\" が重複しています");
    with_external(&format!("{head}, uses: [{{ name: Mail }}, {{ name: Mail }}]")).expect(&[&fields, &kind, &fields, &kind, &same]);
    for item in ["provider", "version", "snapshot", "digest"] {
        let all = external(COPY, ZEROS);
        let without: Vec<&str> = all.split(", ").filter(|part| !part.starts_with(&format!("{item}: "))).collect();
        let found = with_external(&without.join(", ")).found();
        assert!(found.iter().any(|line| line.ends_with(&format!("必須の項目 \"{item}\" がありません"))), "{item}");
    }
}

#[test]
fn ac_0009_04_version_of_an_event_in_use() {
    const MODEL_COPY: &str = "spec/external/pay/model.yaml";
    let model = "format: sdh/model@1\ncontext: shop\nevents:\n  - { name: Mail, version: 1, published: true, fields: [{ name: id, type: string }] }\n";
    with_external(&external(MODEL_COPY, ZEROS)).with(MODEL_COPY, model).expect(&[&format!(
        "SPEC-SCHEMA {AT} 外部 \"pay\" の \"Mail\" に、前提にするイベントの版（version）がありません。写しが ほかの案件の model.yaml のときは必須です（EXTERNAL-PUBLISHED が照合する）"
    )]);
    with_external(&external(COPY, ZEROS)).with(COPY, "openapi: 3.0.0\n").expect(&[]);
}

/// イベントを持つモデルの案件。イベントは 4 行目から 1 行に 1 つ。
fn with_events(events: &str) -> SpecProject {
    SpecProject::new().with("spec/contexts/main/model.yaml", &format!("format: sdh/model@1\ncontext: main\nevents:\n{events}"))
}

#[test]
fn ac_0009_05_published_events() {
    let found = with_events("  - { name: P, published: true }\n  - { name: R, published: true, version: 0, fields: [{ name: x, type: string }] }\n  - { name: Q }\n").found();
    let version = |event: &str| format!("公開するイベント {event} には、1 以上の版（version）が必要です");
    assert_eq!(found.len(), 3);
    assert!(found.iter().all(|line| line.starts_with("SPEC-SCHEMA ")));
    assert_eq!(found.iter().filter(|line| line.contains(&version("P"))).count(), 1);
    assert_eq!(found.iter().filter(|line| line.contains("公開するイベント P には、中身（fields）が必要です。")).count(), 1);
    assert_eq!(found.iter().filter(|line| line.contains(&version("R"))).count(), 1);
}

#[test]
fn ac_0009_06_same_field_twice() {
    for published in ["", "published: true, version: 1, "] {
        let found = with_events(&format!("  - {{ name: Q, {published}fields: [{{ name: x, type: string }}, {{ name: x, type: string }}] }}\n")).found();
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("SPEC-ID ") && found[0].contains("イベント Q の項目 \"x\" が重複しています"));
    }
}

/// `sdh external list --format json` の結果。
fn listed(w: &Workspace) -> Vec<JsonValue> {
    let output = command(w, &["external", "list", "--format", "json"]);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    json_read::parse(&output.stdout).unwrap().get("externals").unwrap().as_array().unwrap().to_vec()
}

fn text<'a>(item: &'a JsonValue, key: &str) -> &'a str {
    item.get(key).unwrap().as_str().unwrap()
}

#[test]
fn ac_0009_07_fixed_digests() {
    for (case, want) in [
        ("25-external-published", "sha256:498f0f627ed657db0b1fe2d9c67d922dc0c6ae0daa0fa11fc918aa7c4404b526"),
        ("23-external", "sha256:eb387b9303ac687af5f3a67f42a2c4c2a8ca9574f15fb7e39c2b08b06b97b493"),
    ] {
        let list = listed(&Workspace::from_case(case));
        assert_eq!(text(&list[0], "actual"), want, "{case}");
    }
}

/// コピーのハッシュ値。
fn digest(content: &[u8]) -> String {
    let digest = Snapshot::of(Some(content)).digest.unwrap().to_string();
    println!("実際: ハッシュ値={digest}");
    digest
}

#[test]
fn ac_0009_08_only_published_events_matter() {
    let model = |state: &str, hidden: &str, published: [&str; 2]| {
        let mut events = vec![format!("  - {{ name: {hidden}, version: 1, fields: [{{ name: a, type: string }}] }}")];
        events.extend(published.iter().map(|e| format!("  - {{ {e} }}")));
        format!("format: sdh/model@1\ncontext: shop\naggregates: [{{ name: Order, states: [{state}] }}]\nevents:\n{}\n", events.join("\n"))
    };
    let confirmed = "name: OrderConfirmed, version: 1, published: true, fields: [{ name: id, type: string }, { name: total, type: Money }]";
    let shipped = "name: OrderShipped, version: 1, published: true, fields: [{ name: id, type: string }]";
    let base = digest(model("draft", "Hidden", [confirmed, shipped]).as_bytes());
    assert_eq!(digest(model("done", "Secret", [confirmed, shipped]).as_bytes()), base);
    assert_eq!(digest(model("draft", "Hidden", [shipped, confirmed]).as_bytes()), base);
    for changed in [
        confirmed.replace("type: Money", "type: string"),
        "name: OrderConfirmed, version: 1, published: true, fields: [{ name: total, type: Money }, { name: id, type: string }]".into(),
        confirmed.replace("version: 1", "version: 2"),
    ] {
        assert_ne!(digest(model("draft", "Hidden", [&changed, shipped]).as_bytes()), base, "{changed}");
    }
}

#[test]
fn ac_0009_09_no_published_event() {
    const EMPTY: &str = "sha256:37517e5f3dc66819f61f5a7bb8ace1921282415f10551d2defa5c3eb0985b570";
    assert_eq!(digest(b"format: sdh/model@1\ncontext: shop\nevents: [{ name: Hidden }]\n"), EMPTY);
}

/// OS の sha256sum で求めた、ファイルの値。
fn sha256sum(w: &Workspace, path: &str) -> String {
    let out = std::process::Command::new("sha256sum").arg(w.join(path)).output().expect("sha256sum を実行できません");
    format!("sha256:{}", String::from_utf8(out.stdout).unwrap().split_whitespace().next().unwrap())
}

#[test]
fn ac_0009_10_whole_file() {
    let w = with_external(&external(COPY, ZEROS)).on_disk();
    w.init_git("a@example.com").git(&["config", "core.autocrlf", "true"]);
    let mut digests = vec![];
    for content in ["openapi: 3.0.0\ninfo: {}\n", "openapi: 3.0.0\r\ninfo: {}\r\n", "format: sdh/model@1\nevents: [\n"] {
        w.write(COPY, content);
        let actual = text(&listed(&w)[0], "actual").to_string();
        assert_eq!(actual, sha256sum(&w, COPY));
        digests.push(actual);
    }
    assert_ne!(digests[0], digests[1]);
}

#[test]
fn ac_0009_11_list_in_json() {
    let list = listed(&Workspace::from_case("23-external"));
    let shown: Vec<(&str, &str)> = list.iter().map(|item| (text(item, "context"), text(item, "status"))).collect();
    println!("実際: 一覧={shown:?}");
    assert_eq!(shown, [("payment-gateway", "changed"), ("mailer", "ok"), ("points", "missing"), ("legacy", "invalid")]);
    for item in &list {
        let JsonValue::Object(entries) = item else { panic!("組でない") };
        let keys: Vec<&str> = entries.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, ["context", "provider", "version", "snapshot", "source", "digest", "actual", "status"]);
    }
    let empty = |key: &str| -> Vec<&str> { list.iter().filter(|item| text(item, key).is_empty()).map(|item| text(item, "context")).collect() };
    assert_eq!(empty("source"), ["mailer", "points", "legacy"]);
    assert_eq!(empty("actual"), ["points", "legacy"]);
}

#[test]
fn ac_0009_12_no_digest() {
    let without = external(COPY, ZEROS).replace(&format!("digest: \"{ZEROS}\", "), "");
    let p = with_external(&without).with(COPY, "openapi: 3.0.0\n");
    p.expect(&[&format!("SPEC-SCHEMA spec/strategic/context-map.yaml:5 contexts[1].external：必須の項目 \"digest\" がありません")]);
    let w = p.on_disk();
    let list = listed(&w);
    assert_eq!((text(&list[0], "status"), text(&list[0], "digest")), ("changed", ""));
    assert_eq!(text(&list[0], "actual"), sha256sum(&w, COPY));
}

#[test]
fn ac_0009_13_list_in_text() {
    let output = command(&Workspace::from_case("23-external"), &["external", "list"]);
    assert_eq!(output.code, 0);
    let mut parts: Vec<Vec<&str>> = vec![];
    for line in output.stdout.lines() {
        if line.starts_with("  ") { parts.last_mut().unwrap().push(line) } else { parts.push(vec![line]) }
    }
    let labels = |part: &[&str]| -> Vec<String> { part[1..].iter().map(|line| line.trim().split('：').next().unwrap().to_string()).collect() };
    assert!(parts[0][0].starts_with("payment-gateway（決済代行 A 社、バージョン 2.3）：コピーが仕様の前提と違う"));
    assert_eq!(labels(&parts[0]), ["コピー", "取得元", "仕様のハッシュ値", "コピーのハッシュ値"]);
    assert!(parts[1][0].starts_with("mailer（"));
    assert_eq!(labels(&parts[1]), ["コピー", "取得元", "コピーのハッシュ値"]);
    assert_eq!(parts[1][2], "  取得元：（書いていない。コピーは人が取り直す）");
    for (part, name) in parts[2..].iter().zip(["points", "legacy"]) {
        assert!(part[0].starts_with(&format!("{name}（")));
        assert_eq!(labels(part), ["コピー", "取得元"]);
    }
    assert_eq!(parts.len(), 4);
}

#[test]
fn ac_0009_14_no_external() {
    let w = SpecProject::new().on_disk();
    assert!(listed(&w).is_empty());
    let output = command(&w, &["external", "list"]);
    assert_eq!((output.code, output.stdout.as_str()), (0, "外部のシステムはありません（context-map.yaml に external を書いたコンテキストが無い）\n"));
}

#[test]
fn ac_0009_15_usage() {
    let w = SpecProject::new().on_disk();
    for output in [raw_command("external", &[]), command(&w, &["external", "list", "x"])] {
        assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (2, "", "使い方: sdh external list [--format text|json]\n"));
    }
    let w = Workspace::from_case("23-external");
    let plain = command(&w, &["external", "list"]);
    assert_eq!(command(&w, &["external", "list", "--format", "xml"]), plain);
    assert_eq!(plain.code, 0);
}

#[test]
fn ac_0009_35_events_are_sorted() {
    const PATH: &str = "spec/external/pay/model.yaml";
    let event = |name: &str, version: u8, fields: &str| format!("  - {{ name: {name}, version: {version}, published: true, fields: [{{ name: order_id, type: string }}{fields}] }}\n");
    let mut events = [event("OrderShipped", 10, ""), event("OrderShipped", 2, ""), event("OrderConfirmed", 1, ", { name: amount, type: Money }")];
    for _ in 0..2 {
        let model = format!("format: sdh/model@1\ncontext: ordering\nevents:\n{}", events.concat());
        let list = listed(&with_external(&external(PATH, ZEROS)).with(PATH, &model).on_disk());
        assert_eq!(text(&list[0], "actual"), "sha256:89bd65d1dc222f117fd3e97e48b9c96191ab7753935bec16bbd069601d09e7a4");
        events.reverse();
    }
}
