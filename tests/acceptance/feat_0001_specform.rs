//! FEAT-0001-SPECFORM の受入テスト：仕様の読み込みと形の検査。
//! 指摘は、法則・位置・メッセージの値で調べる。判定の結果の並びと未観測は、`sdh check` の出力で調べる。

use std::collections::BTreeSet;

use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::specification::application::load::load;
use sdh::specification::domain::identifier::{AcceptanceId, keyword, number_part};

use super::support::judging::{checked, listed};
use super::support::spec_project::{CONTEXT_MAP, FIELD, SpecProject, feature, lines, real_ids};
use super::support::{Workspace, enter, repo_file, repo_root, since_baseline};

mod messages;
mod references;

const MAP: &str = "spec/strategic/context-map.yaml";
const MODEL: &str = "spec/contexts/main/model.yaml";
const NOT_MAP: &str = "ファイルの中身は、キーと値の組（マッピング）でなければなりません";

fn project() -> SpecProject {
    SpecProject::new()
}

/// 流れ FLOW-0001 の中身。steps は 1 行の書き方。
fn flow(head: &str, steps: &str) -> String {
    format!("format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\n{head}steps: {steps}\n")
}

/// 変更要求 CHG-0001 の中身。
fn change(kind: &str, sources: &str, affects: &str, rest: &str) -> String {
    format!("format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: {sources}\nkind: {kind}\naffects: {affects}\nrationale: r\n{rest}")
}

/// 案件の法則 LAW-0001 の中身。法則の ID は 3 行目。
fn law(kind: &str, subject: &str, object: &str) -> String {
    format!(
        "format: sdh/laws@1\nlaws:\n  - id: LAW-0001\n    title: t\n    forbid: {{ kind: {kind}, subject: {subject}, predicate: p, object: {object} }}\n    rationale: r\n"
    )
}

/// 不変条件 1 つを持つモデル。
fn invariant(basis: &str) -> String {
    format!(
        "format: sdh/model@1\ncontext: main\naggregates:\n  - name: Order\n    invariants:\n      - id: INV-0001\n        statement: s\n        rationale: r\n{basis}"
    )
}

fn observation(rest: &str) -> String {
    format!("format: sdh/observation@1\nid: OBS-0001\ntitle: t\nsource: s\n{rest}")
}

#[test]
fn ac_0001_01_several_broken_files() {
    let p = project().with(MODEL, "format: [\n").with("spec/features/FEAT-0001.yaml", "").with("spec/features/FEAT-0005.yaml", "hello\n");
    let found = p.found();
    assert_eq!(found.len(), 4);
    assert!(found[0].starts_with(&format!("SPEC-SCHEMA {MODEL} YAML として読めません：line ")), "{}", found[0]);
    assert_eq!(found[1], "SPEC-SCHEMA spec/features/FEAT-0001.yaml 中身が空です");
    assert_eq!(found[2], format!("SPEC-SCHEMA spec/features/FEAT-0005.yaml:1 {NOT_MAP}"));
    assert_eq!(found[3], "SPEC-SCHEMA spec/features/FEAT-0005.yaml:1 値の型が違います：line 1: cannot unmarshal !!str into spec.Feature");
}

#[test]
fn ac_0001_02_required_files() {
    let w = Workspace::empty();
    std::fs::create_dir(w.join("spec")).unwrap();
    let found = lines(&load(w.path()).unwrap().all_problems("0.9.19"));
    println!("実際: 指摘={found:?}");
    let missing = ["spec/harness.yaml", "spec/field.yaml", MAP].map(|path| format!("SPEC-SCHEMA {path} {path} がありません"));
    assert_eq!(found, missing);
}

/// `sdh check --format json` の結果から、形の誤りの指摘を「法則 位置 メッセージ」にして、出た順に取り出す。
fn form_findings(json: &str) -> Vec<String> {
    let json = json_read::parse(json).unwrap();
    let text = |f: &JsonValue, key: &str| f.get(key).and_then(|v| v.as_str()).unwrap().to_string();
    listed(&json, "findings")
        .iter()
        .filter(|f| ["SPEC-SCHEMA", "SPEC-ID", "SPEC-RATIONALE"].contains(&text(f, "law").as_str()))
        .map(|f| format!("{} {} {}", text(f, "law"), f.get("trace").and_then(|t| t.as_array()).unwrap()[0].as_str().unwrap(), text(f, "message")))
        .collect()
}

#[test]
fn ac_0001_03_order_and_text_of_the_conformance_cases() {
    let mut cases: Vec<String> =
        std::fs::read_dir(repo_root().join("conformance/testdata/cases")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    cases.sort();
    let whole = ["02-schema", "03-ids", "05-references"];
    assert!(whole.iter().all(|case| cases.iter().any(|c| c == case)));
    for case in cases {
        let w = Workspace::from_case(&case);
        let output = enter(&["check", "--root", w.path().to_str().unwrap(), "--format", "json"], "").stdout;
        let expected = since_baseline::json(&case, &repo_file(&format!("conformance/testdata/cases/{case}/expected.json")));
        let found = form_findings(&output);
        println!("実際: {case}={found:#?}");
        assert_eq!(found, form_findings(&expected), "{case}");
        if whole.contains(&case.as_str()) {
            assert_eq!(output, expected, "{case}");
        }
    }
}

#[test]
fn ac_0001_04_unknown_key() {
    project().with("spec/flows/FLOW-0001.yaml", "format: sdh/flow@1\nid: FLOW-0001\ncarries: Money\nsteps: [{ context: main }]\ncolour: red\n").expect(&[
        "SPEC-SCHEMA spec/flows/FLOW-0001.yaml:5 ファイルの先頭：不明な項目 \"colour\" があります",
        "SPEC-SCHEMA spec/flows/FLOW-0001.yaml:1 ファイルの先頭：必須の項目 \"title\" がありません",
    ]);
}

#[test]
fn ac_0001_05_empty_required_value() {
    const PATH: &str = "spec/features/FEAT-0002.yaml";
    for value in ["\"\"", "\"  \"", "null", "~"] {
        project().feature("FEAT-0002", "").replacing(PATH, "title: t", &format!("title: {value}")).expect(&[&format!(
            "SPEC-SCHEMA {PATH}:1 ファイルの先頭：必須の項目 \"title\" がありません"
        )]);
    }
    let found = project().feature("FEAT-0002", "").replacing(PATH, "requirements:\n  - { id: REQ-0002-01, ears: e, rationale: r }", "requirements: []").found();
    assert!(found.contains(&format!("SPEC-SCHEMA {PATH}:1 ファイルの先頭：必須の項目 \"requirements\" がありません")));
}

#[test]
fn ac_0001_06_key_written_twice() {
    let body = |id: &str, lines: &str| {
        let number = &id[5..];
        format!(
            "format: sdh/feature@1\n{lines}requirements: [{{ id: REQ-{number}-01, ears: e, rationale: r }}]\nacceptance: [{{ id: AC@{number}-01, requirement: REQ-{number}-01, given: g, when: w, then: t }}]\n"
        )
    };
    project()
        .with("spec/features/FEAT-0002.yaml", &body("FEAT-0002", "id: FEAT-0002\nid: FEAT-0003\ntitle: t\n"))
        .with("spec/features/FEAT-0004.yaml", &body("FEAT-0004", "id: FEAT-0004\ntitle: a\ntitle: \"\"\n"))
        .with("spec/features/FEAT-0005.yaml", &body("FEAT-0005", "id: FEAT-0005\ntitle: \"\"\ntitle: a\n"))
        .expect(&[
            "SPEC-SCHEMA spec/features/FEAT-0002.yaml:3 ファイルの先頭：項目 \"id\" が 2 回あります",
            "SPEC-SCHEMA spec/features/FEAT-0004.yaml:4 ファイルの先頭：項目 \"title\" が 2 回あります",
            "SPEC-SCHEMA spec/features/FEAT-0004.yaml:1 ファイルの先頭：必須の項目 \"title\" がありません",
            "SPEC-SCHEMA spec/features/FEAT-0005.yaml:4 ファイルの先頭：項目 \"title\" が 2 回あります",
        ]);
}

#[test]
fn ac_0001_07_alias() {
    let p = project().feature("FEAT-0002", "purpose: *t\n").replacing("spec/features/FEAT-0002.yaml", "title: t", "title: &t 題");
    p.expect(&[
        "SPEC-SCHEMA spec/features/FEAT-0002.yaml:4 purpose：YAML の別名（*）は使えません",
        "SPEC-SCHEMA spec/features/FEAT-0002.yaml:4 値の型が違います：line 4: cannot unmarshal !!alias into string",
    ]);
    let purpose = &p.spec().features[0].value.purpose;
    println!("実際: purpose={purpose:?}");
    assert_eq!(purpose, "");
}

#[test]
fn ac_0001_08_story_needs_three_parts() {
    project().with("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\nas: 司書\nwant: 見たい\n").expect(&[
        "SPEC-SCHEMA spec/stories/STORY-0001.yaml:1 ファイルの先頭：必須の項目 \"so_that\" がありません",
    ]);
}

#[test]
fn ac_0001_09_misplaced_yaml() {
    const MESSAGE: &str = "決まった置き場所でない YAML です。検査されません（置き場所は 02 の「ファイルの置き方」）";
    let places = ["spec/notes.yml", "spec/misc/notes.yaml", "spec/detail/x.yaml"];
    let p = places.iter().fold(project().with("spec/external/x.yaml", "a: 1\n"), |p, path| p.with(path, "a: 1\n"));
    p.expect(&places.map(|path| format!("SPEC-SCHEMA {path} {MESSAGE}")).iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn ac_0001_10_records_are_known_places() {
    let mut p = project();
    for path in ["spec/acceptances.yaml", "spec/restarts.yaml", "spec/delegations.yaml"] {
        p = p.with(path, "a: 1\n");
    }
    for dir in ["examinations", "approvals", "reviews", "resolutions", "panels"] {
        p = p.with(&format!("spec/{dir}/model.yaml"), "a: 1\n");
    }
    p.expect(&[]);
}

#[test]
fn ac_0001_11_format_version() {
    let text = flow("", "[{ context: main }]").replace("flow@1", "flow@2");
    project().with("spec/flows/FLOW-0001.yaml", &text).expect(&[
        "SPEC-SCHEMA spec/flows/FLOW-0001.yaml:1 形式の版 \"sdh/flow@2\" は、この版の sdh コマンドでは読めません（読めるのは \"sdh/flow@1\"）。`sdh migrate` で移します",
    ]);
}

#[test]
fn ac_0001_12_format_kind() {
    const PATH: &str = "spec/features/FEAT-0006.yaml";
    project()
        .feature("FEAT-0006", "")
        .replacing(PATH, "sdh/feature@1", "sdh/flow@1")
        .expect(&[&format!("SPEC-SCHEMA {PATH}:1 format は \"sdh/feature@1\" でなければなりません（今は \"sdh/flow@1\"）")]);
}

#[test]
fn ac_0001_13_goals_without_format_are_unobserved() {
    let p = project().with("spec/strategic/quality.yaml", "goals: x\n").with("spec/operations.yaml", "- 自由に書いたもの\n");
    p.expect(&[]);
    let unformatted = p.spec().unformatted;
    println!("実際: 未観測にするファイル={unformatted:?}");
    assert_eq!(unformatted, ["spec/strategic/quality.yaml", "spec/operations.yaml"]);
    let (code, json) = checked(p.on_disk().path());
    let text = |item: &JsonValue, key: &str| item.get(key).unwrap().as_str().unwrap().to_string();
    assert_eq!((code, listed(&json, "findings").iter().filter(|f| text(f, "severity") == "error").count()), (0, 0));
    for (path, broken) in ["spec/strategic/quality.yaml", "spec/operations.yaml"].into_iter().flat_map(|path| ["goals: [\n", "", "- a\n"].map(|text| (path, text))) {
        let unread = project().with(path, broken);
        unread.expect(&[]);
        assert_eq!(unread.spec().unformatted, [path], "{broken:?}");
    }
    for path in ["spec/strategic/quality.yaml", "spec/operations.yaml"] {
        let reasons: Vec<String> = listed(&json, "unobserved").iter().filter(|u| text(u, "what") == path).map(|u| text(u, "reason")).collect();
        assert_eq!(reasons.len(), 1, "{path}");
        assert!(reasons[0].contains("format が無いので、形を検査していない"), "{reasons:?}");
    }
}

#[test]
fn ac_0001_14_front_matter_of_decisions() {
    let head = |n: u8| format!("format: sdh/decision@1\nid: ADR-000{n}\n");
    let p = project()
        .with("spec/decisions/ADR-0001.md", "# 見出し\nfoo: 1\n")
        .with("spec/decisions/ADR-0002.md", "---\n---\n")
        .with("spec/decisions/ADR-0003.md", "---\na: [\n---\n")
        .with("spec/decisions/ADR-0004.md", &format!("---\n{}foo: 1\ntitle: t\n---\n", head(4)))
        .with("spec/decisions/ADR-0005.md", "---\nfoo: 1\n")
        .with("spec/decisions/ADR-0006.md", &format!("\u{feff}---\n{}title: t\nfoo: 1\n---\n", head(6)).replace('\n', "\r\n"));
    let found = p.found();
    assert_eq!(found.len(), 4);
    assert_eq!(found[0], "SPEC-SCHEMA spec/decisions/ADR-0002.md:1 先頭の YAML（--- で囲んだ部分）が空です");
    assert!(found[1].starts_with("SPEC-SCHEMA spec/decisions/ADR-0003.md:1 先頭の YAML を読めません："), "{}", found[1]);
    assert_eq!(found[2], "SPEC-SCHEMA spec/decisions/ADR-0004.md:4 ファイルの先頭：不明な項目 \"foo\" があります");
    assert_eq!(found[3], "SPEC-SCHEMA spec/decisions/ADR-0006.md:5 ファイルの先頭：不明な項目 \"foo\" があります");
}

#[test]
fn ac_0001_15_numbers() {
    let text = flow("", "[{ context: main }]") + "search: { seed: 1.0, trials: abc, min_lines: 0x10, max_lines: \"3\", max_value: ~ }\n";
    project().with("spec/flows/FLOW-0001.yaml", &text).expect(&[
        "SPEC-SCHEMA spec/flows/FLOW-0001.yaml:6 値の型が違います：line 6: cannot unmarshal !!str `abc` into int",
        "SPEC-SCHEMA spec/flows/FLOW-0001.yaml:6 値の型が違います：line 6: cannot unmarshal !!str `3` into int",
    ]);
}

#[test]
fn ac_0001_16_list_and_bool() {
    let p = project()
        .with("spec/features/FEAT-0002.yaml", "format: sdh/feature@1\nid: FEAT-0002\ntitle: t\nrequirements: x\nacceptance:\n  - { id: AC@0002-01, requirement: \"\", given: g, when: w, then: t }\n")
        .with(MODEL, "format: sdh/model@1\ncontext: main\nevents:\n  - name: Paid\n    published: yes\n");
    let found = p.found();
    assert!(found.contains(&"SPEC-SCHEMA spec/features/FEAT-0002.yaml:4 値の型が違います：line 4: cannot unmarshal !!str `x` into []T".to_string()));
    assert!(found.contains(&format!("SPEC-SCHEMA {MODEL}:5 値の型が違います：line 5: cannot unmarshal !!str `yes` into bool")));
    let published = p.spec().models[0].value.events[0].published;
    println!("実際: published={published}");
    assert!(!published);
}

#[test]
fn ac_0001_17_vocabulary() {
    let map = format!(
        "{CONTEXT_MAP}    role: planet\n  - name: shop\nrelations:\n  - id: REL-0001\n    upstream: main\n    downstream: shop\n    pattern: friend\n    carries: [Money]\n    translations:\n      - {{ id: TR-0001, value: Money, source: guess, from: {{ a: b }}, to: {{ a: c }}, rationale: r }}\n"
    );
    project()
        .with(MAP, &map)
        .with("spec/changes/CHG-0001.yaml", &change("rename", "[x]", "[main]", "cause: mistake\n"))
        .with(MODEL, &(invariant("        basis: [{ kind: hearsay, ref: x }]\n") + "value_objects: [{ name: Money }]\n"))
        .with("spec/laws.yaml", &law("relationx", "{ context: main }", "{}"))
        .expect(&[
            &format!("SPEC-SCHEMA {MAP}:3 role \"planet\" は使えません（使えるのは stellar-core・orbital）"),
            &format!("SPEC-SCHEMA {MAP}:7 pattern \"friend\" は使えません（使えるのは customer-supplier・conformist・anticorruption-layer・open-host-service・published-language・shared-kernel・partnership・separate-ways）"),
            &format!("SPEC-SCHEMA {MAP}:13 source \"guess\" は使えません（使えるのは raw・upstream）"),
            "SPEC-SCHEMA spec/changes/CHG-0001.yaml:2 kind \"rename\" は使えません（使えるのは add・modify・shrink・remove）",
            "SPEC-SCHEMA spec/changes/CHG-0001.yaml:2 cause \"mistake\" は使えません（使えるのは environment・learning・correction）",
            &format!("SPEC-SCHEMA {MODEL}:6 basis の kind \"hearsay\" は使えません（使えるのは law・contract・standard・internal-rule・decision）"),
            "SPEC-SCHEMA spec/laws.yaml:3 forbid の kind \"relationx\" は使えません（使えるのは component・relation・capability・state・effect・authority・contract・convention・translation・runtime・trace）",
        ]);
}

const STATUS_NOTE: &str = "は書きません。書く途中か承認済みかは、審査・承認の記録から sdh コマンドが決めます（status に書くのは live・deprecated だけ。書く途中なら status を書かない）";

#[test]
fn ac_0001_18_status() {
    project()
        .with(MAP, &format!("{CONTEXT_MAP}    status: approved\n"))
        .with("spec/flows/FLOW-0001.yaml", &flow("status: done\n", "[{ context: main }]"))
        .feature("FEAT-0002", "status: draft\n")
        .feature("FEAT-0003", "status: live\n")
        .feature("FEAT-0004", "status: deprecated\n")
        .expect(&[
            &format!("SPEC-SCHEMA {MAP}:3 status \"approved\" {STATUS_NOTE}"),
            &format!("SPEC-SCHEMA spec/features/FEAT-0002.yaml:2 status \"draft\" {STATUS_NOTE}"),
            "SPEC-SCHEMA spec/flows/FLOW-0001.yaml:2 status \"done\" は使えません（使えるのは live・deprecated）",
        ]);
}

/// 検査範囲に、コードの読み方の項目を足した案件。
fn with_code(code: &str) -> SpecProject {
    let p = project();
    let field = format!("{}code:\n{code}", FIELD);
    p.with("spec/field.yaml", &field)
}

#[test]
fn ac_0001_19_readers() {
    with_code("  readers:\n    - { lang: csharp, by: visual }\n    - { lang: ruby, by: telescope, encoding: latin1 }\n    - { lang: netcobol, by: telescope, format: wide }\n    - { lang: go, by: hand }\n").expect(&[
        "SPEC-SCHEMA spec/field.yaml 目視で読む言語 \"csharp\" には、ファイルの拡張子（extensions）が必要です",
        "SPEC-SCHEMA spec/field.yaml コード解析で読む言語 \"ruby\" は使えません（使えるのは go・java・typescript・python・netcobol・rust・cedar）",
        "SPEC-SCHEMA spec/field.yaml encoding \"latin1\" は使えません（使えるのは utf-8・shift_jis・euc-jp）",
        "SPEC-SCHEMA spec/field.yaml NetCOBOL の format \"wide\" は使えません（使えるのは fixed・free）",
        "SPEC-SCHEMA spec/field.yaml readers の by \"hand\" は使えません（使えるのは telescope・visual）",
    ]);
}

#[test]
fn ac_0001_20_law_selectors() {
    project().with("spec/laws.yaml", &law("relation", "{ target: a, role: planet }", "{ foo: a, target: ok }")).expect(&[
        "SPEC-SCHEMA spec/laws.yaml:3 subject の選び方 \"target\" は使えません（使えるのは context・role・layer）",
        "SPEC-SCHEMA spec/laws.yaml:3 object の選び方 \"foo\" は使えません（使えるのは context・role・layer・target）",
        "SPEC-SCHEMA spec/laws.yaml:3 role \"planet\" は使えません（使えるのは stellar-core・orbital）",
    ]);
}

#[test]
fn ac_0001_21_valid_basis() {
    for basis in ["", "        basis: []\n", "        basis:\n          - { kind: internal-rule, ref: 経理規程 3.2 }\n          - { kind: standard, ref: JIS X 0401 }\n"] {
        project().with(MODEL, &invariant(basis)).expect(&[]);
    }
}

#[test]
fn ac_0001_22_invalid_basis() {
    for (basis, want) in [
        ("[{ kind: law }]", "aggregates[0].invariants[0].basis[0]：必須の項目 \"ref\" がありません"),
        ("[{ ref: 消費税法 }]", "aggregates[0].invariants[0].basis[0]：必須の項目 \"kind\" がありません"),
        ("[{ kind: law, ref: 消費税法, article: 28 }]", "aggregates[0].invariants[0].basis[0]：不明な項目 \"article\" があります"),
        ("{ kind: law, ref: 消費税法 }", "値の型が違います：line 9: cannot unmarshal !!map into []T"),
    ] {
        project().with(MODEL, &invariant(&format!("        basis: {basis}\n"))).expect(&[&format!("SPEC-SCHEMA {MODEL}:9 {want}")]);
    }
}

#[test]
fn ac_0001_23_thresholds() {
    let quality = "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: s, threshold: { min: 5, max: 1 } }\n  - { id: QLT-0002, statement: s, threshold: {} }\n  - { id: QLT-0003, statement: s, threshold: { min: 3, max: 3 } }\n";
    project()
        .with("spec/strategic/quality.yaml", quality)
        .with("spec/observations/OBS-0001.yaml", &observation("measurements:\n  - { target: QLT-0003, value: 3 }\n  - { target: QLT-0003 }\n"))
        .expect(&[
            "SPEC-SCHEMA spec/strategic/quality.yaml:3 QLT-0001 のしきい値は、min（5）が max（1）より大きくなっています",
            "SPEC-SCHEMA spec/strategic/quality.yaml:4 QLT-0002 のしきい値（threshold）に min も max もありません",
            "SPEC-SCHEMA spec/observations/OBS-0001.yaml:7 measurements[1]：必須の項目 \"value\" がありません",
        ]);
}

fn with_review(review: &str) -> SpecProject {
    project().with("spec/harness.yaml", &format!("format: sdh/harness@1\nreview: {review}\n"))
}

#[test]
fn ac_0001_24_solo() {
    with_review("{ solo: { stages: [strategy, model], trusted: [\" \"], max_contexts: -1 } }").expect(&[
        "SPEC-SCHEMA spec/harness.yaml review.solo.stages の \"strategy\" は使えません（使えるのは model・feature・verify・change）",
        "SPEC-SCHEMA spec/harness.yaml review.solo.trusted に、空の値があります（git の user.email を書く）",
        "SPEC-SCHEMA spec/harness.yaml review.solo.max_contexts は 0 以上の数です",
    ]);
    with_review("{ solo: { stages: [model], trusted: [a], max_contexts: 0, max_corrections: -1, max_rounds: -1 } }").expect(&[
        "SPEC-SCHEMA spec/harness.yaml review.solo.max_corrections は 0 以上の数です",
        "SPEC-SCHEMA spec/harness.yaml review.solo.max_rounds は 0 以上の数です",
    ]);
    with_review("{ solo: { stages: [model], trusted: [a], max_contexts: 0, max_corrections: 0, max_rounds: 0 } }").expect(&[]);
}

#[test]
fn ac_0001_25_rework() {
    with_review("{ rework: { rounds: -1, max_stages: -1, diff_percent: 101, root_percent: 0, feature_percent: 100 } }").expect(&[
        "SPEC-SCHEMA spec/harness.yaml review.rework.rounds は 0 以上の数です",
        "SPEC-SCHEMA spec/harness.yaml review.rework.max_stages は 0 以上の数です",
        "SPEC-SCHEMA spec/harness.yaml review.rework.diff_percent は 0 から 100 までの数（百分率）です",
    ]);
}

#[test]
fn ac_0001_26_transition_needs_both_ends() {
    let model = |confirm: &str| {
        format!(
            "format: sdh/model@1\ncontext: main\naggregates:\n  - name: Order\n    commands:\n      - {{ name: confirm, {confirm} }}\n      - {{ name: cancel, from: [draft], to: done }}\n      - {{ name: note }}\n"
        )
    };
    for (confirm, have, lack) in [("from: [draft]", "from", "to"), ("to: done", "to", "from")] {
        project().with(MODEL, &model(confirm)).expect(&[&format!(
            "SPEC-SCHEMA {MODEL}:6 集約 Order の操作 confirm に {have} だけがあります。遷移は from（遷移元）と to（遷移先）の両方を書きます（{lack} がありません）"
        )]);
    }
}
