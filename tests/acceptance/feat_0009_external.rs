//! FEAT-0009-EXTERNAL の受入テスト：外部の仕様書のコピー、公開するイベント、`sdh external list`。

use sdh::foundation::domain::json::{JsonValue, ToJson};
use sdh::foundation::domain::json_read;
use sdh::specification::domain::external_status::{CopyStatus, external_copies};
use sdh::specification::domain::published::Snapshot;
use sdh::verdict::domain::law::ALWAYS_ON;
use sdh::verdict::domain::report::Report;

use super::support::code_project::{code_project, go, judged_on_disk};
use super::support::judging::{DetailTexts, Want, checked, expected, input_on_disk, judged, judged_from, judged_project, messages, of_law, unobserved_of};
use super::support::spec_project::{CONTEXT_MAP, SpecProject, command, raw_command};
use super::support::Workspace;

const COPY: &str = "spec/external/pay/api.yaml";
const ZEROS: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
/// 相手の約束の項目 1 つ。
const FIELDS: &str = "fields: [{ name: id, type: string }]";
const PLACE: &str = "は、spec/external/ の下に置きます（.. や絶対パスは使えません）";
const AT: &str = "spec/strategic/context-map.yaml:4";
const MAP: &str = "spec/strategic/context-map.yaml";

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

const EVENT_FILE: &str = "spec/contexts/main/model.yaml";

/// イベントを持つモデルの案件。イベントは 4 行目から 1 行に 1 つ。
fn with_events(events: &str) -> SpecProject {
    SpecProject::new().with(EVENT_FILE, &format!("format: sdh/model@1\ncontext: main\nevents:\n{events}"))
}

#[test]
fn ac_0009_05_published_events() {
    with_events("  - { name: P, published: true }\n  - { name: R, published: true, version: 0, fields: [{ name: x, type: string }] }\n  - { name: Q }\n").expect(&[
        &format!("SPEC-SCHEMA {EVENT_FILE}:4 公開するイベント P には、1 以上の版（version）が必要です"),
        &format!("SPEC-SCHEMA {EVENT_FILE}:4 公開するイベント P には、中身（fields）が必要です。公開の契約の版を確かめるため（CONTRACT-VERSION）"),
        &format!("SPEC-SCHEMA {EVENT_FILE}:5 公開するイベント R には、1 以上の版（version）が必要です"),
    ]);
}

#[test]
fn ac_0009_06_same_field_twice() {
    for published in ["", "published: true, version: 1, "] {
        with_events(&format!("  - {{ name: Q, {published}fields: [{{ name: x, type: string }}, {{ name: x, type: string }}] }}\n"))
            .expect(&[&format!("SPEC-ID {EVENT_FILE}:4 イベント Q の項目 \"x\" が重複しています")]);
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

/// OS の sha256sum で求めた、ファイルの値。Windows のパスのように `\` を含む名前では、行の先頭に `\` が付くので除く。
fn sha256sum(w: &Workspace, path: &str) -> String {
    let out = std::process::Command::new("sha256sum").arg(w.join(path)).output().expect("sha256sum を実行できません");
    format!("sha256:{}", String::from_utf8(out.stdout).unwrap().split_whitespace().next().unwrap().trim_start_matches('\\'))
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
    p.expect(&["SPEC-SCHEMA spec/strategic/context-map.yaml:5 contexts[1].external：必須の項目 \"digest\" がありません"]);
    let w = p.on_disk();
    let list = listed(&w);
    assert_eq!((text(&list[0], "status"), text(&list[0], "digest")), ("changed", ""));
    assert_eq!(text(&list[0], "actual"), sha256sum(&w, COPY));
    let (code, json) = checked(w.path());
    let of = |law: &str| json.get("findings").unwrap().as_array().unwrap().iter().filter(|f| text(f, "law") == law).map(|f| text(f, "message")).collect::<Vec<_>>();
    assert_eq!((code, of("SPEC-SCHEMA")), (1, vec!["contexts[1].external：必須の項目 \"digest\" がありません"]));
    assert_eq!(of("EXTERNAL-SNAPSHOT"), Vec::<&str>::new());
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

const RELATION: &str = "relations:\n  - { id: REL-0001, upstream: pay, downstream: main, pattern: conformist, rationale: r }\n";
const API: &str = "openapi: 3.0.0\n";

/// コピーが API で、仕様の digest が渡した値の案件。relations は context-map.yaml の終わりに足す。
fn copied(digest: &str, relations: &str) -> SpecProject {
    let contexts = format!("{CONTEXT_MAP}  - name: pay\n    external: {{ {} }}\n", external(COPY, digest));
    SpecProject::new().with(MAP, &format!("{contexts}{relations}")).with(COPY, API)
}

#[test]
fn ac_0009_16_changed_copy() {
    let actual = digest(API.as_bytes());
    let report = judged_project(&copied(ZEROS, RELATION));
    assert_eq!(report.verdict.name(), "fail");
    let found = of_law(&report, "EXTERNAL-SNAPSHOT");
    assert_eq!((found.len(), found[0].severity.name()), (1, "error"));
    for part in ["外部 pay（A）", COPY, "バージョン 1・", ZEROS, &actual] {
        assert!(found[0].message.contains(part), "{part}");
    }
    assert!(found[0].question.contains("sdh impact REL-0001"));
    assert_eq!(found[0].trace, [AT, COPY]);
    let alone = judged_project(&copied(ZEROS, ""));
    assert!(of_law(&alone, "EXTERNAL-SNAPSHOT")[0].question.contains("この外部を上流にする関係がありません"));
}

#[test]
fn ac_0009_17_missing_copy() {
    let report = judged_project(&with_external(&external(COPY, ZEROS)));
    assert_eq!(messages(&report, "EXTERNAL-SNAPSHOT"), [format!("外部 pay（A）のコピー {COPY} がありません")]);
    let found = of_law(&report, "EXTERNAL-SNAPSHOT")[0];
    assert_eq!((found.severity.name(), found.trace.as_slice()), ("error", &[AT.to_string()][..]));
}

#[test]
fn ac_0009_18_same_copy() {
    let p = copied(&digest(API.as_bytes()), RELATION);
    assert_eq!(of_law(&judged_project(&p), "EXTERNAL-SNAPSHOT").len(), 0);
    let output = command(&p.on_disk(), &["external", "list"]);
    assert!(output.stdout.lines().next().unwrap().ends_with("コピーは仕様の前提どおり"));
}

#[test]
fn ac_0009_19_copy_in_a_wrong_place() {
    let report = judged_project(&with_external(&external("spec/other/api.yaml", ZEROS)));
    assert_eq!(of_law(&report, "EXTERNAL-SNAPSHOT").len(), 0);
    assert_eq!(messages(&report, "SPEC-SCHEMA"), [format!("外部 \"pay\" の写し \"spec/other/api.yaml\" {PLACE}")]);
    assert_eq!(messages(&report, "EXTERNAL-REFRESH").len(), 1);
}

/// 期待する結果のうち、法則の指摘だけ。
fn expected_of(case: &str, law: &str) -> Vec<JsonValue> {
    let all = expected(case);
    let findings = all.get("findings").unwrap().as_array().unwrap();
    findings.iter().filter(|f| text(f, "law") == law).cloned().collect()
}

fn json_of(report: &Report, law: &str) -> Vec<JsonValue> {
    of_law(report, law).into_iter().map(ToJson::to_json).collect()
}

#[test]
fn ac_0009_24_changed_events() {
    let report = judged(&input_on_disk(Workspace::from_case("25-external-published").path()));
    let found = of_law(&report, "EXTERNAL-PUBLISHED");
    assert_eq!(found.len(), 4);
    assert!(found.iter().all(|f| f.severity.name() == "error"));
    let one = |parts: &[&str]| assert_eq!(found.iter().filter(|f| parts.iter().all(|p| f.message.contains(p))).count(), 1, "{parts:?}");
    one(&["OrderCancelled", "公開しているのは ordering.OrderConfirmed"]);
    one(&["バージョンが、前提の 2 から 1 に変わっています"]);
    one(&["項目 amount の型が、前提の integer ではなく Money です"]);
    one(&["項目 discount は"]);
    assert_eq!(json_of(&report, "EXTERNAL-PUBLISHED"), expected_of("25-external-published", "EXTERNAL-PUBLISHED"));
}

const EVENTS: &str = "spec/external/pay/model.yaml";

/// 相手の公開するイベントを使う案件。events は公開するイベントの一覧、uses は使うイベント 1 つ。
fn using(events: &str, uses: &str) -> SpecProject {
    let model = format!("format: sdh/model@1\ncontext: shop\nevents: [{events}]\n");
    let external = format!("provider: A, version: \"1\", snapshot: {EVENTS}, digest: \"{}\", uses: [{{ {uses} }}]", digest(model.as_bytes()));
    with_external(&external).with(EVENTS, &model)
}

const DONE: &str = "{ name: Done, version: 1, published: true, fields: [{ name: id, type: string }, { name: more, type: string }] }";

#[test]
fn ac_0009_25_two_events_of_the_same_name() {
    let report = judged_project(&using(&format!("{DONE}, {DONE}"), "name: Done, version: 1, fields: [{ name: gone, type: string }]"));
    let found = messages(&report, "EXTERNAL-PUBLISHED");
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("に当たるイベントが、相手の公開するイベントに複数あります"));
    assert_eq!(of_law(&report, "EXTERNAL-PUBLISHED")[0].severity.name(), "error");
}

#[test]
fn ac_0009_26_field_that_is_not_used() {
    let p = using(DONE, "name: Done, version: 1, fields: [{ name: id, type: string }]");
    assert_eq!(of_law(&judged_project(&p), "EXTERNAL-PUBLISHED").len(), 0);
}

/// 外部のコンテキスト。sources の値が、外部ごとの取得元（空なら書かない）。4 行目から 2 行に 1 つ。
fn with_sources(sources: &[&str]) -> SpecProject {
    let one = |(i, source): (usize, &&str)| {
        let source = if source.is_empty() { String::new() } else { format!(", source: \"{source}\"") };
        format!("  - name: x{i}\n    external: {{ {}{source} }}\n", external(COPY, ZEROS))
    };
    SpecProject::new().with(MAP, &format!("{CONTEXT_MAP}{}", sources.iter().enumerate().map(one).collect::<String>()))
}

const URL: &str = "https://example.com/api.yaml";
const NO_WORKFLOW: &str = "外部のコピーを取り直すワークフローがありません";

#[test]
fn ac_0009_27_no_source() {
    let report = judged_project(&with_sources(&["", URL, "", URL, ""]));
    let found = of_law(&report, "EXTERNAL-REFRESH");
    assert!(found.iter().all(|f| f.severity.name() == "warning"));
    for name in ["x0", "x2", "x4"] {
        assert_eq!(found.iter().filter(|f| f.message.contains(&format!("外部 {name} に、コピーの取得元（source）がありません"))).count(), 1);
    }
    let workflow: Vec<_> = found.iter().filter(|f| f.message.contains(NO_WORKFLOW)).collect();
    assert_eq!((found.len(), workflow.len(), workflow[0].degree), (4, 1, 2.0));
    assert_eq!(workflow[0].trace, [format!("{MAP}:6")]);
}

#[test]
fn ac_0009_28_workflow() {
    let calls = "    - run: sdh external list --format json\n";
    for (file, content, reported) in [("x.yml", calls, false), ("x.yaml", calls, false), ("x.yml", "    # - run: sdh external list\n", true), ("x.txt", calls, true)] {
        let report = judged_project(&with_sources(&[URL]).with(&format!(".github/workflows/{file}"), content));
        assert_eq!(messages(&report, "EXTERNAL-REFRESH").iter().any(|m| m.contains(NO_WORKFLOW)), reported, "{file} {content}");
    }
}

#[test]
fn ac_0009_29_laws_that_are_not_selected() {
    for case in ["23-external", "24-external-acl", "25-external-published"] {
        let w = Workspace::from_case(case);
        let results = |w: &Workspace| {
            let report = judged(&input_on_disk(w.path()));
            ALWAYS_ON.iter().filter(|law| law.starts_with("EXTERNAL-")).flat_map(|law| json_of(&report, law)).collect::<Vec<_>>()
        };
        let before = results(&w);
        let field = w.read("spec/field.yaml");
        let laws = field.lines().find(|line| line.starts_with("laws:")).unwrap();
        w.write("spec/field.yaml", field.replace(laws, "laws: [SPEC-BLUR]"));
        assert_eq!(results(&w), before);
        for law in ALWAYS_ON.iter().filter(|law| law.starts_with("EXTERNAL-")) {
            assert_eq!(before.iter().filter(|f| text(f, "law") == *law).cloned().collect::<Vec<_>>(), expected_of(case, law), "{case} {law}");
        }
    }
}

/// 公開するイベント a.Done を持つ案件。イベントは 4 行目。
fn publishing(event: &str) -> SpecProject {
    SpecProject::new()
        .with("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [CONTRACT-VERSION]\n")
        .with(MAP, "format: sdh/context-map@1\ncontexts:\n  - name: a\n")
        .with("spec/contexts/a/model.yaml", &format!("format: sdh/model@1\ncontext: a\nevents:\n{event}"))
}

fn done(version: u8, fields: &[&str]) -> String {
    let fields: Vec<String> = fields.iter().map(|name| format!("{{ name: {name}, type: string }}")).collect();
    format!("  - {{ name: Done, version: {version}, published: true, fields: [{}] }}\n", fields.join(", "))
}

#[test]
fn ac_0009_30_fields_changed_in_the_same_version() {
    let base = publishing(&done(1, &["id"]));
    let same = judged_from(&base, &publishing(&done(1, &["id", "at"])));
    assert_eq!(messages(&same, "CONTRACT-VERSION"), ["公開するイベント a.Done の中身（fields）が変わったのに、版が 1 のままです"]);
    assert_eq!(same.verdict.name(), "fail");
    let raised = judged_from(&base, &publishing(&done(2, &["id", "at"])));
    assert_eq!(of_law(&raised, "CONTRACT-VERSION").len(), 0);
    assert_ne!(raised.verdict.name(), "fail");
}

#[test]
fn ac_0009_31_version_goes_down() {
    for fields in [&["id"][..], &["id", "at"]] {
        let report = judged_from(&publishing(&done(2, &["id"])), &publishing(&done(1, fields)));
        assert_eq!(messages(&report, "CONTRACT-VERSION"), ["公開するイベント a.Done の版が 2 から 1 に下がっています"]);
    }
}

#[test]
fn ac_0009_32_changes_that_are_not_reported() {
    let hidden = |fields| done(1, fields).replace("published: true, ", "");
    let cases = [
        (done(1, &["id", "at"]), done(1, &["at", "id"])),
        (hidden(&["id"]), hidden(&["id", "at"])),
        (done(1, &["id"]), String::new()),
        (done(1, &["id"]), hidden(&["id"])),
    ];
    for (base, now) in cases {
        assert_eq!(of_law(&judged_from(&publishing(&base), &publishing(&now)), "CONTRACT-VERSION").len(), 0, "{now}");
    }
}

#[test]
fn ac_0009_33_no_base() {
    let report = judged_project(&publishing(&done(1, &["id"])));
    let found: Vec<(&str, &str)> = unobserved_of(&report, "CONTRACT-VERSION").iter().map(|u| (u.what.as_str(), u.reason.as_str())).collect();
    assert_eq!(found, [("公開の契約の版（CONTRACT-VERSION）", "比較する基点が無い（sdh check --base <基点> で確認する）")]);
}

#[test]
fn ac_0009_34_text_of_every_finding() {
    let texts = DetailTexts::read("FEAT-0009-EXTERNAL");
    type Values<'a> = &'a [&'a str];
    let check = |report: &Report, (law, part): (&'static str, &str), message: Values, question: Values, (severity, degree): (&'static str, f64), trace: &[&str]| {
        let (message, question) = texts.text(law, part, message, question);
        let trace = trace.iter().map(|x| x.to_string()).collect();
        Want { law, gap: "spec", severity, degree, message, question, trace, facts: vec![] }.check(report);
    };
    const ERROR: (&str, f64) = ("error", 1.0);
    let actual = digest(API.as_bytes());
    let values = ["pay", "A", COPY, "1", ZEROS, &actual];
    let snapshot = ("EXTERNAL-SNAPSHOT", "が、仕様が前提に");
    check(&judged_project(&copied(ZEROS, RELATION)), snapshot, &values, &["影響する範囲は sdh impact REL-0001 で分かります"], ERROR, &[AT, COPY]);
    let nobody = "この外部を上流にする関係がありません。影響する範囲は、人が確認してください";
    check(&judged_project(&copied(ZEROS, "")), snapshot, &values, &[nobody], ERROR, &[AT, COPY]);
    let missing = judged_project(&with_external(&external(COPY, ZEROS)));
    check(&missing, ("EXTERNAL-SNAPSHOT", " がありません"), &["pay", "A", COPY], &[], ERROR, &[AT]);

    let published = |part| ("EXTERNAL-PUBLISHED", part);
    let trace = [AT, EVENTS];
    let gone = "は、相手の公開するイベントにありません（";
    check(&judged_project(&using(DONE, "name: Gone, version: 1")), published(gone), &["pay", "Gone", "shop.Done"], &[], ERROR, &trace);
    check(&judged_project(&using("", "name: Gone, version: 1")), published(gone), &["pay", "Gone", "なし"], &[], ERROR, &trace);
    let twice = using(&format!("{DONE}, {DONE}"), "name: Done, version: 1");
    check(&judged_project(&twice), published("複数あります"), &["pay", "Done", "shop.Done・shop.Done"], &[], ERROR, &trace);
    let different = judged_project(&using(DONE, "name: Done, version: 2, fields: [{ name: id, type: Id }, { name: gone, type: string }]"));
    check(&different, published("に変わっています"), &["pay", "shop.Done", "2", "1"], &[], ERROR, &trace);
    check(&different, published("は、相手の公開するイベントにありません"), &["pay", "shop.Done", "gone"], &[], ERROR, &trace);
    check(&different, published("ではなく"), &["pay", "shop.Done", "id", "Id", "string"], &[], ERROR, &trace);

    let refresh = judged_project(&with_sources(&["", URL, URL]));
    let place = |line: usize| format!("{MAP}:{line}");
    check(&refresh, ("EXTERNAL-REFRESH", "（source）が"), &["x0"], &[], ("warning", 1.0), &[&place(4)]);
    check(&refresh, ("EXTERNAL-REFRESH", "ワークフロー"), &[], &[], ("warning", 2.0), &[&place(6)]);

    let base = publishing(&done(2, &["id"]));
    let event = "spec/contexts/a/model.yaml:4";
    check(&judged_from(&base, &publishing(&done(1, &["id"]))), ("CONTRACT-VERSION", "に下がっています"), &["a.Done", "2", "1"], &[], ERROR, &[event]);
    check(&judged_from(&base, &publishing(&done(2, &["at"]))), ("CONTRACT-VERSION", "のままです"), &["a.Done", "2"], &[], ERROR, &[event]);

    let uses = "{ name: pay, type: Req, fields: [{ name: id, type: string }, { name: x, type: string }, { name: y, type: string }] }, { name: ask, type: Gone, fields: [{ name: id, type: string }] }";
    let w = translating(uses, "type Req struct {\n\tID string\n\tMemo string\n}\n").on_disk();
    let input = input_on_disk(w.path());
    let report = judged(&input);
    let acl = |part, message: Values, (severity, degree), trace: &[&str], predicates: &[&str]| {
        let (message, question) = texts.text("EXTERNAL-ACL-FIELDS", part, message, &[]);
        let id = |predicate: &&str| input.observed.facts.iter().rfind(|f| f.predicate() == *predicate).unwrap().id().to_string();
        let (trace, facts) = (trace.iter().map(|x| x.to_string()).collect(), predicates.iter().map(id).collect());
        Want { law: "EXTERNAL-ACL-FIELDS", gap: "inner-gap", severity, degree, message, question, trace, facts }.check(&report);
    };
    acl("見つかりません", &["pay", "ask", "Gone"], ("warning", 1.0), &[AT], &[]);
    acl("持っていません", &["pay", "pay", "x・y", "Req"], ("error", 2.0), &[AT, "src/main/domain/x.go:3"], &["declares_type", "declares_record"]);
    acl("の約束（uses の fields）にありません", &["Req", "Memo", "pay", "pay"], ("warning", 1.0), &["src/main/domain/x.go:5", AT], &["declares_field"]);

    let head = format!("provider: A, version: \"1\", snapshot: {COPY}, digest: \"{ZEROS}\"");
    let using_mail = |uses: &str| judged_project(&with_external(&format!("{head}, uses: [{uses}]")));
    let (schema, id) = (|part| ("SPEC-SCHEMA", part), |part| ("SPEC-ID", part));
    check(&judged_project(&with_external(&external("spec/x.yaml", ZEROS))), schema("の写し"), &["pay", "spec/x.yaml"], &[], ERROR, &[AT]);
    // `<16 進 64 桁>` は、この文字のまま出る
    check(&judged_project(&with_external(&external(COPY, "abc"))), schema("の digest"), &["pay", "abc", "<16 進 64 桁>"], &[], ERROR, &[AT]);
    check(&judged_project(&with_external(&head)), schema("（uses）がありません"), &["pay"], &[], ERROR, &[AT]);
    let mail = format!("{{ name: Mail, type: Mail, {FIELDS} }}");
    check(&using_mail(&format!("{mail}, {mail}")), id("の uses に"), &["pay", "Mail"], &[], ERROR, &[AT]);
    check(&using_mail("{ name: Mail, type: Mail }"), schema("（fields）がありません"), &["pay", "Mail"], &[], ERROR, &[AT]);
    check(&using_mail(&format!("{{ name: Mail, {FIELDS} }}")), schema("（type）がありません"), &["pay", "Mail"], &[], ERROR, &[AT]);
    let without_version = judged_project(&using(DONE, "name: Done, type: Done, fields: [{ name: id, type: string }]"));
    check(&without_version, schema("前提にするイベントの版"), &["pay", "Done"], &[], ERROR, &[AT]);
    let event = format!("{EVENT_FILE}:4");
    let published = judged_project(&with_events("  - { name: P, published: true }\n"));
    check(&published, schema("中身（fields）が必要です"), &["P"], &[], ERROR, &[&event]);
    check(&published, schema("1 以上の版"), &["P"], &[], ERROR, &[&event]);
    let twice = with_events("  - { name: Q, fields: [{ name: x, type: string }, { name: x, type: string }] }\n");
    check(&judged_project(&twice), id("の項目"), &["Q", "x"], &[], ERROR, &[&event]);

    assert_eq!(texts.unused().into_iter().collect::<Vec<_>>(), Vec::<&str>::new());
}

/// 外部 pay の操作 uses を使い、翻訳する層の型を Go で書いた案件。型は 3 行目から。
fn translating(uses: &str, types: &str) -> SpecProject {
    let external = format!("provider: A, version: \"1\", snapshot: {COPY}, digest: \"{ZEROS}\", uses: [{uses}]");
    code_project("[SPEC-ID]", &["go"], &["name: main", &format!("name: pay, external: {{ {external} }}")], &[])
        .replacing("spec/field.yaml", "contexts: [main, pay]", "contexts: [main]")
        .with("src/main/domain/x.go", &go("domain", &[], types))
}

const ACL: &str = "EXTERNAL-ACL-FIELDS";

#[test]
fn ac_0009_20_fields_of_the_conformance_case() {
    let report = judged(&input_on_disk(Workspace::from_case("24-external-acl").path()));
    let found = |message: &str| {
        let found: Vec<_> = of_law(&report, ACL).into_iter().filter(|f| f.message == message).collect();
        assert_eq!(found.len(), 1, "{message}");
        (found[0].severity.name(), found[0].degree)
    };
    assert_eq!(found("外部 payment-gateway の authorize の項目 currency を、翻訳する層の型 AuthorizeRequest が持っていません"), ("error", 1.0));
    let extra = "翻訳する層の型 AuthorizeRequest の項目 Memo は、外部 payment-gateway の authorize の約束（uses の fields）にありません";
    assert_eq!(found(extra).0, "warning");
    assert_eq!(json_of(&report, ACL), expected_of("24-external-acl", ACL));
}

#[test]
fn ac_0009_21_names_of_fields() {
    let uses = "{ name: pay, type: Req, fields: [{ name: order_id, type: integer }] }";
    let found = |field: &str| {
        let report = judged_on_disk(&translating(uses, &format!("type Req struct {{\n\t{field}\n}}\n")));
        of_law(&report, ACL).iter().map(|f| (f.severity.name(), f.message.clone())).collect::<Vec<_>>()
    };
    for field in ["OrderID int", "Order_Id int", "Foo int `json:\"order_id\"`", "Foo int `json:\"order-id\"`"] {
        assert_eq!(found(field), [], "{field}");
    }
    let renamed = found("OrderID int `json:\"oid\"`");
    assert!(renamed.contains(&("error", "外部 pay の pay の項目 order_id を、翻訳する層の型 Req が持っていません".to_string())));
}

#[test]
fn ac_0009_22_no_type() {
    let uses = "{ name: pay, type: Req, fields: [{ name: id, type: string }] }";
    let report = judged_on_disk(&translating(uses, "type Other struct{ ID string }\n"));
    let found = of_law(&report, ACL);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity.name(), "warning");
    assert!(found[0].message.contains("型 Req が、検査範囲のコードに見つかりません。項目を照合していません"));
    assert_eq!(unobserved_of(&report, ACL).len(), 0);
}

#[test]
fn ac_0009_23_type_without_fields() {
    let uses = "{ name: ask, type: Req, fields: [{ name: id, type: string }] }";
    let report = judged_on_disk(&translating(uses, "type Req string\n"));
    assert_eq!(of_law(&report, ACL).len(), 0);
    let found = unobserved_of(&report, ACL);
    assert_eq!(found.len(), 1);
    let what = &found[0].what;
    assert!(what.starts_with("外部 pay の ask の項目と、型 Req（") && what.ends_with("）の照合（EXTERNAL-ACL-FIELDS）"), "{what}");
    assert_eq!(
        found[0].reason,
        "型の項目を読めない（項目を持つ形の型でないか、項目を読めない言語。項目を読めるのは Go・Java・TypeScript・Python・Rust）"
    );
}
