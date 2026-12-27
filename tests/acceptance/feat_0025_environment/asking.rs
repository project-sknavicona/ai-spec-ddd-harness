//! 一覧・影響範囲・要判断事項・資料。

use super::*;
use crate::feat_0019_explain::pages::{Viewed, text as plain};
use crate::support::confirming::Confirming;

const RUNTIME: &str = "used_in: [runtime], contexts: [a]";

fn listed(w: &Workspace, options: &[&str]) -> (Output, Vec<JsonValue>) {
    let output = w.sdh(&[&["env", "list", "--format", "json"], options].concat());
    show(&format!("env list {options:?}"), &output);
    let states = list(&json_read::parse(&output.stdout).unwrap(), "environment_states").to_vec();
    (output, states)
}

fn keys(json: &JsonValue) -> Vec<&str> {
    let JsonValue::Object(items) = json else { panic!("オブジェクトではない") };
    items.iter().map(|(key, _)| key.as_str()).collect()
}

fn tested(id: &str, outcome: &str, at: &str) -> RecordedContract {
    recorded(id, vec![result("test", "TestX", outcome, at)])
}

#[test]
fn ac_0025_43_list_json() {
    // 書いた順が、ID の順と違う
    let items = [
        item("ENV-0006", TEST),
        item("ENV-0001", &format!("environments: [windows, linux], {TEST}")),
        item("ENV-0002", TEST),
        item("ENV-0003", TEST),
        item("ENV-0004", &format!("statement: 別の意味の文, {TEST}")),
        item("ENV-0005", "version: \"2\", verify: { by: version }"),
    ];
    let w = project(&items).on_disk();
    record(&w, "windows", vec![tested("ENV-0001", "fail", AT)]);
    let differs = RecordedContract { version: "3".into(), ..recorded("ENV-0005", vec![result("version", "", "", AT)]) };
    record(
        &w,
        "linux",
        vec![tested("ENV-0001", "pass", AT), tested("ENV-0002", "fail", AT), tested("ENV-0003", "pass", "2025-01-01T00:00:00Z"), tested("ENV-0004", "pass", AT), differs],
    );
    let (output, states) = listed(&w, &["--today", DAY]);
    assert_eq!(output.code, 0);
    let shown: Vec<(&str, &str, &str)> = states.iter().map(|s| (text(s, "id"), text(s, "environment"), text(s, "state"))).collect();
    assert_eq!(
        shown,
        [
            ("ENV-0006", "linux", "unconfirmed"),
            ("ENV-0001", "windows", "broken"),
            ("ENV-0001", "linux", "held"),
            ("ENV-0002", "linux", "broken"),
            ("ENV-0003", "linux", "expired"),
            ("ENV-0004", "linux", "changed"),
            ("ENV-0005", "linux", "version_differs"),
        ]
    );
    let want = [
        "id", "statement", "environment", "used_in", "contexts", "breaks", "method", "state", "reason", "failed", "checked_at", "version", "expected_version",
        "max_age_days", "age_unchecked",
    ];
    assert!(states.iter().all(|s| keys(s) == want));
    assert_eq!((texts(&states[1], "failed"), texts(&states[2], "failed")), (vec!["TestX".to_string()], vec![]));
    assert_eq!((text(&states[2], "checked_at"), text(&states[0], "checked_at")), (AT, ""));
}

#[test]
fn ac_0025_44_list_age() {
    let w = project(&[item("ENV-0001", TEST), item("ENV-0002", TEST), item("ENV-0003", TEST), item("ENV-0004", "version: \"2\", verify: { by: version }")]).on_disk();
    let old = "2025-01-01T00:00:00Z";
    let differs = RecordedContract { version: "3".into(), ..recorded("ENV-0004", vec![result("version", "", "", old)]) };
    record(&w, "linux", vec![tested("ENV-0001", "pass", old), tested("ENV-0002", "fail", old), differs]);
    let unchecked = |options: &[&str]| listed(&w, options).1.iter().map(|s| s.get("age_unchecked") == Some(&JsonValue::Bool(true))).collect::<Vec<_>>();
    assert_eq!(text(&listed(&w, &[]).1[0], "state"), "held");
    assert_eq!(unchecked(&[]), [true, false, false, true]);
    assert_eq!(unchecked(&["--today", DAY]), [false; 4]);
    let output = w.sdh(&["env", "list"]);
    show("env list", &output);
    assert!(output.stdout.contains("ENV-0001（環境 linux）：成り立っている（古さは確認していない）\n"));
    assert_eq!(output.stdout.matches("古さは確認していない").count(), 2);
}

#[test]
fn ac_0025_45_list_text() {
    let w = project(&[item("ENV-0001-A", TEST)]).on_disk();
    record(&w, "linux", vec![tested("ENV-0001-A", "fail", AT)]);
    let output = w.sdh(&["env", "list"]);
    show("env list", &output);
    let want = format!(
        "ENV-0001-A（環境 linux）：崩れている\n  前提：ENV-0001-A の前提\n  使う場面：ビルド\n  崩れたときに起きること：動かない\n  検証の手段：テスト\n  確認した時刻：{AT}\n  失敗したテスト：{}\n",
        "TestX"
    );
    assert_eq!((output.code, output.stdout), (0, want));
    let none = project(&[]).on_disk();
    let output = none.sdh(&["env", "list"]);
    show("env list", &output);
    assert_eq!((output.code, output.stdout.as_str()), (0, "環境契約はありません（field.yaml の environment_contracts に書いていない）\n"));
    let (output, states) = listed(&none, &[]);
    assert_eq!((output.code, states.len()), (0, 0));
}

#[test]
fn ac_0025_46_list_usage() {
    let w = project(&[]).on_disk();
    for options in [&["--format", "xml"][..], &["--today", "2026-02-30"], &["x"]] {
        let output = w.sdh(&[&["env", "list"], options].concat());
        show(&format!("env list {options:?}"), &output);
        assert_eq!((output.code, output.stdout.is_empty(), output.stderr.is_empty()), (2, true, false));
    }
}

fn impact(w: &Workspace, args: &[&str]) -> Output {
    let output = w.sdh(&[&["impact"], args].concat());
    show(&format!("impact {args:?}"), &output);
    output
}

fn impact_json(w: &Workspace, id: &str) -> JsonValue {
    let output = impact(w, &["--format", "json", id]);
    assert_eq!(output.code, 0);
    json_read::parse(&output.stdout).unwrap()
}

/// b で使う ENV-0001-A と、それに依存する機能仕様 FEAT-0002。
fn depended() -> Workspace {
    let runtime = item("ENV-0001-A", "used_in: [runtime, test], contexts: [b], verify: { by: test }");
    let p = project(&[runtime, item("ENV-0002-B", "")]).with(
        "spec/features/FEAT-0002.yaml",
        "format: sdh/feature@1\nid: FEAT-0002\ntitle: t\nrequirements:\n  - { id: REQ-0002-01, ears: e, rationale: r, touches: { context: a, contracts: [ENV-0001-A] } }\nacceptance:\n  - { id: AC@0002-01, requirement: REQ-0002-01, given: g, when: w, then: t }\n",
    );
    let p = p.with("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nkind: modify\ncause: environment\naffects: [ENV-0001-A]\nsources: [\"#1\"]\nreason: r\n");
    let p = p.with("spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Order\n    root: Order\n    invariants: []\n");
    let w = p.on_disk();
    w.write("src/b/domain/b.go", go("domain", &[], "type B struct{}\n")).write("src/b/domain/env_test.go", go_tests(&[("TestEnv", "ENV-0001")]));
    let ac = crate::support::spec_project::real_ids("AC@0002-01");
    w.write("src/a/domain/a.go", go("domain", &[], "type Order struct{}\n")).write("src/a/domain/ac_test.go", go_tests(&[("TestAC", &ac)]));
    w
}

#[test]
fn ac_0025_47_impact() {
    let w = depended();
    let ac = crate::support::spec_project::real_ids("AC@0002-01");
    let json = impact_json(&w, "ENV-0001-A");
    let spec = texts(&json, "spec");
    assert!(["FEAT-0002", "REQ-0002-01", &ac, "コンテキスト b", "ENV-0001-A"].iter().all(|id| spec.iter().any(|s| s == id)));
    assert!(texts(&json, "code").iter().any(|c| c.starts_with("src/b/domain")));
    assert_eq!(texts(&json, "tests"), ["src/a/domain/ac_test.go", "src/b/domain/env_test.go"]);
    assert_eq!(keys(&json)[..4], ["origin", "basis", "environment_contracts", "spec"]);
    let contracts = list(&json, "environment_contracts");
    assert_eq!((contracts.len(), keys(&contracts[0])), (1, vec!["id", "used_in", "breaks", "tests"]));
    assert_eq!((text(&contracts[0], "id"), text(&contracts[0], "breaks")), ("ENV-0001-A", "動かない"));
    assert_eq!(texts(&contracts[0], "used_in"), ["runtime", "test"]);
    assert_eq!(text(&list(&contracts[0], "tests")[0], "test"), "TestEnv");
    let output = impact(&w, &["ENV-0001-A"]);
    let lines: Vec<&str> = output.stdout.lines().collect();
    assert_eq!(lines[..2], ["起点：ENV-0001-A", "環境契約（使う場面と、崩れたときに起きること）："]);
    assert!(lines[2].contains("使う場面：動作・テスト") && lines[2].contains("動かない"));
}

#[test]
fn ac_0025_48_impact_build() {
    let w = depended();
    let output = impact(&w, &["ENV-0002-B"]);
    assert_eq!(output.code, 0);
    assert!(output.stdout.contains("  ENV-0002-B  使う場面：ビルド。崩れたときに起きること：動かない\n"));
    let untraceable = output.stdout.split("たどれない部分：\n").nth(1).unwrap();
    assert!(untraceable.starts_with("  ENV-0002-B（依存する要求も、使うコンテキストも書かれていない）\n"));
}

#[test]
fn ac_0025_49_impact_other() {
    let w = depended();
    let order = impact_json(&w, "Order");
    let want = ["origin", "basis", "spec", "code", "tests", "acceptance", "retests", "monitoring", "untraceable", "rework", "non_claims"];
    println!("実際: Order の項目={:?}", keys(&order));
    assert_eq!(keys(&order), want);
    let change = impact_json(&w, "CHG-0001");
    assert_eq!(text(&list(&change, "environment_contracts")[0], "id"), "ENV-0001-A");
}

/// sdh resolve が出す、環境契約についての要判断事項。鍵と、項目の ID。
fn asked(p: &SpecProject, bundle: &str) -> Vec<(String, Vec<String>)> {
    let points = Confirming::new(p).points(bundle);
    let wanted = points.iter().filter(|p| ["F10", "F11", "R11"].contains(&p.key.rule()));
    let asked: Vec<_> = wanted.map(|p| (p.key.to_string(), p.items.iter().map(|i| i.text.clone()).collect())).collect();
    println!("実際: {bundle} の要判断事項={asked:?}");
    asked
}

#[test]
fn ac_0025_50_decision_field() {
    let none = code_project("[builtin/*]", &["go"], &["name: a"], &[]);
    assert_eq!(asked(&none, "field"), [("F10:field-environment".to_string(), vec![])]);
    assert!(asked(&project(&[]), "field").is_empty());
    let two = project(&[item("ENV-0001-A", ""), item("ENV-0002-B", ""), item("ENV-0003-C", TEST)]);
    assert_eq!(asked(&two, "field"), [("F11:field-environment".to_string(), vec!["ENV-0001-A".to_string(), "ENV-0002-B".to_string()])]);
    let output = none.on_disk().sdh(&["resolve", "field"]);
    show("resolve field", &output);
    assert!(output.stdout.contains("F10:field-environment"));
}

#[test]
fn ac_0025_51_decision_feature() {
    let p = || project(&[item("ENV-0001-A", RUNTIME), item("ENV-0002-B", "")]);
    let want = || [("R11:req-REQ-0001-01".to_string(), vec!["ENV-0001-A".to_string()])];
    assert_eq!(asked(&p().touching("{ context: a }"), "feature"), want());
    let depending = || p().touching("{ context: a, contracts: [ENV-0001-A] }");
    assert!(asked(&depending(), "feature").is_empty());
    let deprecated = depending().replacing("spec/features/FEAT-0001.yaml", "title: t\n", "title: t\nstatus: deprecated\n");
    assert_eq!(asked(&deprecated, "feature"), want());
}

#[test]
fn ac_0025_52_show() {
    let c = Confirming::new(&project(&[item("ENV-0001-A", &format!("environments: [linux, windows], {TEST}"))]));
    record(&c.0, "linux", vec![tested("ENV-0001-A", "pass", AT)]);
    record(&c.0, "windows", vec![tested("ENV-0001-A", "fail", AT)]);
    let section = |c: &Confirming| {
        let page = Viewed::new(c).full_text("field");
        let (_, rest) = page.split_once("id=\"field-environment\"").expect("環境契約の節が無い");
        let shown = plain(rest.split("id=\"field-out\"").next().unwrap());
        println!("実際: 環境契約の節={shown}");
        shown
    };
    let shown = section(&c);
    for want in ["ENV-0001-A", "ENV-0001-A の前提", "ビルド", "テスト", "動かない"] {
        assert!(shown.contains(want), "{want}");
    }
    let (linux, windows) = shown.split_once("windows").unwrap();
    let linux = linux.rsplit_once("linux").unwrap().1;
    assert!(linux.contains("成り立っている") && linux.contains("古さは確認していない"));
    assert!(windows.contains("崩れている") && !windows.contains("古さは確認していない"));
    assert!(section(&Confirming::new(&code_project("[builtin/*]", &["go"], &["name: a"], &[]))).contains("書かれていません。"));
}
