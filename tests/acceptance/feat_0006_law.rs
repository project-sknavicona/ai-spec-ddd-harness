//! FEAT-0006-LAW の受入テスト：組み込みの法則。

use sdh::foundation::domain::json::JsonValue;
use sdh::observation::domain::fact::{Evidence, Fact, FactKind, Origin, SourceLocation};
use sdh::observation::domain::source_digest::SourceDigest;
use sdh::specification::application::load;
use sdh::specification::domain::bundle::{BundleName, Stage};
use sdh::specification::domain::detail::read_details;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffState, SignoffStatus};
use sdh::verdict::domain::input::{Baseline, JudgeInput};
use sdh::verdict::domain::report::Report;

use super::support::Workspace;
use super::support::confirming::{APPROVER, AUTHOR, Confirming, full_project, reasons};
use super::support::judging::{baseline, checked, input_of, input_on_disk, judged, judged_from, judged_project, listed, messages, of_law, unobserved_of};
use super::support::spec_project::SpecProject;

mod all_laws;
mod code;
mod planned;

const MAP: &str = "spec/strategic/context-map.yaml";
const MODEL: &str = "spec/contexts/a/model.yaml";
const FEATURE: &str = "spec/features/FEAT-0001.yaml";
const CHANGE: &str = "spec/changes/CHG-0001.yaml";
const QUALITY: &str = "spec/strategic/quality.yaml";

/// 稼働中のコンテキスト a と b がある案件。rest は context-map.yaml の 5 行目から後。
fn live(rest: &str) -> SpecProject {
    SpecProject::new()
        .with("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\nlaws: [SPEC-*]\n")
        .with(MAP, &format!("format: sdh/context-map@1\ncontexts:\n  - {{ name: a, status: live }}\n  - {{ name: b, status: live }}\n{rest}"))
}

/// コンテキスト a のモデル。body は 3 行目から後。
fn with_model(p: SpecProject, body: &str) -> SpecProject {
    p.with(MODEL, &format!("format: sdh/model@1\ncontext: a\n{body}"))
}

fn with_laws(p: SpecProject, laws: &str) -> SpecProject {
    p.with("spec/field.yaml", &format!("format: sdh/field@1\ncontexts: [a, b]\nlaws: {laws}\n"))
}

/// 変更要求を置く。
fn requesting(p: SpecProject, affects: &str) -> SpecProject {
    p.with(CHANGE, &format!("format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [s]\nkind: modify\naffects: [{affects}]\nrationale: r\n"))
}

fn at(file: &str, line: usize) -> String {
    format!("{file}:{line}")
}

#[test]
fn ac_0006_01_missing_rationale() {
    let project = |invariant: &str, translation: &str| {
        let relation = format!(
            "relations:\n  - id: REL-0001\n    upstream: a\n    downstream: b\n    pattern: customer-supplier\n    translations:\n      - {{ id: TR-0001, value: Money, source: raw, from: {{ x: 1 }}, to: {{ x: 1 }}, rationale: \"{translation}\" }}\n"
        );
        with_model(live(&relation), &format!("aggregates:\n  - name: Order\n    root: Order\n    invariants:\n      - {{ id: INV-0001, statement: s{invariant} }}\n"))
    };
    let report = judged_project(&project("", " "));
    let found: Vec<(&str, &str)> = of_law(&report, "SPEC-RATIONALE").iter().map(|f| (f.trace[0].as_str(), f.message.as_str())).collect();
    let want = [
        (at(MODEL, 7), "aggregates[0].invariants[0]：理由（rationale）がありません"),
        (at(MAP, 11), "relations[0].translations[0]：理由（rationale）がありません"),
    ];
    assert_eq!(found, want.each_ref().map(|(at, message)| (at.as_str(), *message)));
    assert_eq!(of_law(&judged_project(&project(", rationale: r", "r")), "SPEC-RATIONALE").len(), 0);
}

#[test]
fn ac_0006_02_optional_rationale() {
    let relation = "relations:\n  - { id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier }\n";
    let p = with_model(live(relation), "aggregates:\n  - { name: Order, root: Order, invariants: [{ id: INV-0001, statement: s, rationale: r }] }\n");
    assert_eq!(of_law(&judged_project(&p), "SPEC-RATIONALE").len(), 0);
}

/// 稼働中の機能仕様 FEAT-0001-ONE。受入基準は 8 行目から 1 行に 1 つ。
const LIVE_FEATURE: &str = "format: sdh/feature@1\nid: FEAT-0001-ONE\ntitle: t\nstatus: live\nrequirements:\n  - { id: REQ-0001-01-ONE, ears: e, rationale: r }\nacceptance:\n  - { id: AC@0001-01-ONE, requirement: REQ-0001-01-ONE, given: g, when: w, then: t }\n  - { id: AC@0001-02-TWO, requirement: REQ-0001-01-ONE, given: g, when: w, then: t }\n";
const LIVE_FEATURE_FILE: &str = "spec/features/FEAT-0001-ONE.yaml";

#[test]
fn ac_0006_03_changed_acceptance() {
    let base = live("").with(LIVE_FEATURE_FILE, LIVE_FEATURE);
    let cases = [
        ("", true),
        ("AC@0001-02-TWO", true),
        ("AC@0001-01-ONE", false),
        ("REQ-0001-01-ONE", false),
        ("FEAT-0001-ONE", false),
    ];
    for (affects, reported) in cases {
        let changed = LIVE_FEATURE.replacen("then: t", "then: changed", 1);
        let now = requesting(live("").with(LIVE_FEATURE_FILE, &changed), affects);
        let want = concat!("稼働中の AC-", "0001-01-ONE が、変更要求なしに変わっています");
        assert_eq!(messages(&judged_from(&base, &now), "SPEC-LIVE-CHANGE"), if reported { vec![want] } else { vec![] }, "{affects}");
    }
}

/// 集約 Order を持つモデル。
fn order(invariants: &str, commands: &str) -> String {
    format!("aggregates:\n  - name: Order\n    root: Order\n    invariants: [{invariants}]\n    commands: [{commands}]\n")
}

const INVARIANT_1: &str = "{ id: INV-0001, statement: s, rationale: r }";
const INVARIANT_2: &str = "{ id: INV-0002, statement: s, rationale: r }";

#[test]
fn ac_0006_04_removed_aggregate() {
    let base = with_model(live(""), &order(&format!("{INVARIANT_1}, {INVARIANT_2}"), ""));
    let report = judged_from(&base, &with_model(live(""), ""));
    assert_eq!(messages(&report, "SPEC-LIVE-CHANGE"), ["稼働中の a.Order が、変更要求なしに消えています"]);
}

#[test]
fn ac_0006_05_added_elements() {
    let base = with_model(live(""), &order(INVARIANT_1, "")).with(LIVE_FEATURE_FILE, LIVE_FEATURE);
    let added = format!("{LIVE_FEATURE}  - {{ id: AC@0001-04-FOUR, requirement: REQ-0001-01-ONE, given: g, when: w, then: t }}\n");
    let now = || with_model(live(""), &order(&format!("{INVARIANT_1}, {INVARIANT_2}"), "{ name: go }")).with(LIVE_FEATURE_FILE, &added);
    let feature = concat!("稼働中の FEAT-0001-ONE が、変更要求なしに変わっています（AC-", "0001-04-FOUR を追加）");
    let aggregate = "稼働中の a.Order が、変更要求なしに変わっています（a.Order.go を追加）";
    let mut found = messages(&judged_from(&base, &now()), "SPEC-LIVE-CHANGE").into_iter().map(str::to_string).collect::<Vec<_>>();
    found.sort();
    assert_eq!(found, [feature, aggregate]);
    assert_eq!(messages(&judged_from(&base, &requesting(now(), "AC@0001-04-FOUR")), "SPEC-LIVE-CHANGE"), [aggregate]);
}

#[test]
fn ac_0006_06_live_relations() {
    let project = |pattern: &str| {
        let relation = |id: &str, upstream: &str, rest: &str| format!("  - {{ id: {id}, upstream: {upstream}, downstream: b, pattern: {pattern}, rationale: r{rest} }}\n");
        let relations = [relation("REL-0001", "a", ""), relation("REL-0002", "c", ""), relation("REL-0003", "a", ", status: deprecated")];
        live(&format!("  - {{ name: c, status: draft }}\nrelations:\n{}", relations.concat()))
    };
    let report = judged_from(&project("customer-supplier"), &project("conformist"));
    assert_eq!(messages(&report, "SPEC-LIVE-CHANGE"), ["稼働中の REL-0001 が、変更要求なしに変わっています"]);
}

#[test]
fn ac_0006_07_no_base() {
    let p = with_model(live(""), &order(INVARIANT_1, ""));
    let no_spec = Workspace::empty();
    let empty = Baseline { commit: "HEAD".into(), spec: load::load(no_spec.path()).ok().map(|loaded| loaded.spec) };
    assert!(empty.spec.is_none());
    for input in [input_of(&p), JudgeInput { base: Some(empty), ..input_of(&p) }] {
        let report = judged(&input);
        assert_eq!(of_law(&report, "SPEC-LIVE-CHANGE").len(), 0);
        let found = unobserved_of(&report, "SPEC-LIVE-CHANGE");
        assert_eq!(found.len(), 1);
        let want = ("稼働中の仕様の変更（SPEC-LIVE-CHANGE）", "比較する基点が無い（sdh check --base <基点> で確認する）");
        assert_eq!((found[0].what.as_str(), found[0].reason.as_str()), want);
    }
}

/// 集約 Order・値オブジェクト Money・方針 2 つと、流れ FLOW-0001 のある案件。
fn touched() -> SpecProject {
    let body = "value_objects:\n  - { name: Money }\naggregates:\n  - { name: Order, root: Order }\npolicies:\n  - { id: POL-0001, name: TaxOrder, statement: s, rationale: r, order: { before: [x] } }\n  - { id: POL-0002, name: Other, statement: s, rationale: r }\n";
    with_model(live("relations:\n  - { id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier, carries: [Money] }\n"), body)
        .with("spec/flows/FLOW-0001.yaml", "format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\nsteps: [{ context: a }, { context: b, via: REL-0001 }]\n")
}

/// 要求を (ears, touches) の一覧で書いた機能仕様。1 つ目の要求は 5 行目で、1 行に 1 つ。
fn with_requirements(p: SpecProject, requirements: &[(&str, &str)]) -> SpecProject {
    let line = |(i, (ears, touches)): (usize, &(&str, &str))| {
        let touches = if touches.is_empty() { String::new() } else { format!(", touches: {touches}") };
        format!("  - {{ id: REQ-0001-{:02}, ears: \"{ears}\", rationale: r{touches} }}\n", i + 1)
    };
    let requirements: String = requirements.iter().enumerate().map(line).collect();
    p.with(FEATURE, &format!("format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n{requirements}acceptance:\n  - {{ id: AC@0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }}\n"))
}

const NO_ELEMENT: &str = "どの集約・方針・流れに触れるかが書かれていません（touches が無いか、コンテキストだけ）";
const NO_ORDER: &str = "処理の順序に関わる言葉があるのに、順序（order）を持つ方針を参照していません";
const TOUCHES_ORDER: &str = "{ context: a, elements: [Order] }";

#[test]
fn ac_0006_08_requirement_without_an_element() {
    let requirements = [("e", ""), ("e", "{ context: a }"), ("e", TOUCHES_ORDER), ("e", "{ context: a, flows: [FLOW-0001] }")];
    let report = judged_project(&with_requirements(touched(), &requirements));
    assert_eq!(messages(&report, "SPEC-BLUR"), [format!("REQ-0001-01：{NO_ELEMENT}"), format!("REQ-0001-02：{NO_ELEMENT}")]);
    assert!(of_law(&report, "SPEC-BLUR").iter().all(|f| f.severity.name() == "warning"));
}

#[test]
fn ac_0006_09_value_object_without_a_flow() {
    let requirements = [("e", "{ context: a, elements: [Money] }"), ("e", "{ context: a, elements: [Money], flows: [FLOW-0001] }")];
    let report = judged_project(&with_requirements(touched(), &requirements));
    assert_eq!(messages(&report, "SPEC-BLUR"), ["REQ-0001-01：値オブジェクト Money に触れるのに、その値をやり取りする流れが書かれていません"]);
}

#[test]
fn ac_0006_10_words_of_order() {
    for word in ["前に", "後に", "してから", "より先", "の後", "before", "after"] {
        for (elements, reported) in [("Order", true), ("Order, POL-0002", true), ("Order, POL-0001", false), ("Order, TaxOrder", false)] {
            let touches = format!("{{ context: a, elements: [{elements}] }}");
            let report = judged_project(&with_requirements(touched(), &[(&format!("x {word} y"), &touches)]));
            let want = if reported { vec![format!("REQ-0001-01：{NO_ORDER}")] } else { vec![] };
            assert_eq!(messages(&report, "SPEC-BLUR"), want, "{word} [{elements}]");
        }
        let report = judged_project(&with_requirements(touched(), &[(&format!("x {word} y"), "")]));
        assert_eq!(messages(&report, "SPEC-BLUR"), [format!("REQ-0001-01：{NO_ELEMENT}")]);
    }
}

#[test]
fn ac_0006_11_words_that_cannot_be_checked() {
    let words = ["適切に", "適切な", "速やかに", "すみやかに", "必要に応じて", "合理的な範囲", "原則として", "使いやすい", "法令を遵守", "法令遵守"];
    let requirements: String = (0..10).map(|i| format!("  - {{ id: REQ-0001-{:02}, ears: \"x{}y\", rationale: r, touches: {TOUCHES_ORDER} }}\n", i + 1, words[i])).collect();
    let acceptance: String =
        (0..10).map(|i| format!("  - {{ id: AC@0001-{:02}, requirement: REQ-0001-{:02}, given: g, when: w, then: \"x{}y\" }}\n", i + 1, i + 1, words[i])).collect();
    let p = touched().with(FEATURE, &format!("format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n{requirements}acceptance:\n{acceptance}"));
    let report = judged_project(&p);
    let mut found: Vec<(String, String)> = of_law(&report, "SPEC-BLUR").iter().map(|f| (f.trace[0].clone(), f.message.clone())).collect();
    let line = |i: usize, id: &str, item: &str, first: usize| {
        (at(FEATURE, first + i), format!("{id}-0001-{:02}：{item} に、検証できない語があります（「{}」）", i + 1, words[i]))
    };
    let mut want: Vec<(String, String)> = (0..10).flat_map(|i| [line(i, "REQ", "ears", 5), line(i, "AC", "then", 16)]).collect();
    found.sort();
    want.sort();
    assert_eq!(found.len(), 20);
    assert_eq!(found, want);
}

#[test]
fn ac_0006_12_one_warning_per_text() {
    let ears = "注文を受けたとき、システムは速やかに、適切な通知を送らなければならない";
    let report = judged_project(&with_requirements(touched(), &[(ears, TOUCHES_ORDER)]));
    assert_eq!(messages(&report, "SPEC-BLUR"), ["REQ-0001-01：ears に、検証できない語があります（「適切な」「速やかに」）"]);
}

#[test]
fn ac_0006_13_other_words() {
    let p = with_requirements(touched(), &[("e", TOUCHES_ORDER)]).replacing(
        FEATURE,
        "given: g, when: w, then: t }\n",
        "given: 速やかに, when: 速やかに, then: 適切性の検査の結果が 0 件である }\n  - { id: AC@0001-02, requirement: REQ-0001-01, given: g, when: w, then: 原則 P4 に従う }\n",
    );
    assert_eq!(of_law(&judged_project(&p), "SPEC-BLUR").len(), 0);
}

/// 集約 1 つのモデルを、STATE-* だけで検査する案件。集約は 4 行目、commands の 1 つ目は 8 行目から 1 行に 1 つ。
fn states(states: &str, terminal: &str, commands: &[&str]) -> SpecProject {
    let commands: String = commands.iter().map(|c| format!("      - {{ {c} }}\n")).collect();
    let commands = if commands.is_empty() { "    commands: []\n".to_string() } else { format!("    commands:\n{commands}") };
    let body = format!("aggregates:\n  - name: Order\n    root: Order\n    states: [{states}]\n    terminal: [{terminal}]\n{commands}");
    with_laws(with_model(live(""), &body), "[STATE-*]")
}

fn undeclared(what: &str) -> String {
    format!("集約 a.Order の{what} は、states に宣言されていません")
}

#[test]
fn ac_0006_32_undeclared_states() {
    let p = states("draft, confirmed", "closed", &["name: confirm, from: [draft], to: confirmd", "name: reopen, from: [shipped], to: draft"]);
    let report = judged_project(&p);
    let found = of_law(&report, "STATE-UNDECLARED");
    let mut texts = messages(&report, "STATE-UNDECLARED");
    texts.sort();
    let mut want = [undeclared("操作 confirm の遷移先 confirmd"), undeclared("操作 reopen の遷移元 shipped"), undeclared("終端の状態 closed")];
    want.sort();
    assert_eq!(texts, want);
    assert!(found.iter().all(|f| f.severity.name() == "error"));
    let first = found.iter().find(|f| f.message.contains("confirmd")).unwrap();
    assert_eq!(first.trace, [at(MODEL, 9), at(MODEL, 4)]);
}

#[test]
fn ac_0006_33_declared_states() {
    let report = judged_project(&states(
        "draft, confirmed, cancelled",
        "cancelled",
        &["name: confirm, from: [draft], to: confirmed", "name: cancel, from: [draft, confirmed], to: cancelled"],
    ));
    assert!(report.findings.is_empty() && report.unobserved.is_empty());
}

#[test]
fn ac_0006_34_transitions_of_visual_facts() {
    let mut input = input_of(&states("draft, confirmed", "confirmed", &["name: confirm, from: [draft], to: confirmed"]));
    let value = JsonValue::object([("command", "ship"), ("from", "draft"), ("to", "shipped"), ("context", "a")].map(|(k, v)| (k, JsonValue::str(v))));
    let evidence = Evidence {
        origin: Origin::Visual,
        source: SourceLocation::at("src/a/order.go", 3),
        digest: Some(SourceDigest::of(b"")),
        observer: "a.ndjson#1".into(),
    };
    input.observed.facts.push(Fact::new(FactKind::State, "model", "a.Order", "has_transition", value, evidence));
    assert_eq!(of_law(&judged(&input), "STATE-UNDECLARED").len(), 0);
}

/// 状態の観測事実の ID。command は、遷移のときだけ使う。
fn state_fact(input: &JudgeInput, predicate: &str, command: &str) -> String {
    let found: Vec<&Fact> = input.observed.facts.iter().filter(|f| f.predicate() == predicate && (command.is_empty() || f.text("command") == command)).collect();
    assert_eq!(found.len(), 1, "{predicate} {command}");
    found[0].id().as_str().to_string()
}

#[test]
fn ac_0006_35_unreachable_states() {
    let p = states(
        "draft, confirmed, cancelled, archived",
        "",
        &["name: confirm, from: [draft], to: confirmed", "name: archive, from: [cancelled], to: archived"],
    );
    let input = input_of(&p);
    let report = judged(&input);
    let found = of_law(&report, "STATE-UNREACHABLE");
    assert_eq!(found.len(), 2);
    let of = |state: &str| found.iter().find(|f| f.message.contains(&format!("の状態 {state} に"))).unwrap();
    of("cancelled");
    let facts: Vec<&str> = of("archived").facts.iter().map(|id| id.as_str()).collect();
    assert_eq!(facts, [state_fact(&input, "has_states", ""), state_fact(&input, "has_transition", "archive")]);
}

#[test]
fn ac_0006_36_cycle_of_states() {
    let report = judged_project(&states("open, suspended", "", &["name: suspend, from: [open], to: suspended", "name: resume, from: [suspended], to: open"]));
    assert_eq!(of_law(&report, "STATE-UNREACHABLE").len() + of_law(&report, "STATE-DEAD-END").len(), 0);
}

#[test]
fn ac_0006_37_no_transitions() {
    let body = "aggregates:\n  - { name: Order, root: Order, states: [open, closed] }\n  - { name: Cart, root: Cart, states: [open] }\n";
    let report = judged_project(&with_laws(with_model(live(""), body), "[STATE-*]"));
    assert_eq!(of_law(&report, "STATE-UNREACHABLE").len() + of_law(&report, "STATE-DEAD-END").len(), 0);
    assert_eq!(report.unobserved.len(), 1);
    assert!(report.unobserved[0].what.contains("a.Order"));
    assert_eq!(report.unobserved[0].reason, "遷移（commands の from・to）が書かれていない");
}

#[test]
fn ac_0006_38_states_without_an_exit() {
    let commands = ["name: confirm, from: [draft], to: confirmed", "name: cancel, from: [draft], to: cancelled"];
    for (terminal, want) in [("", vec!["cancelled", "confirmed"]), ("cancelled", vec!["confirmed"]), ("confirmed, cancelled", vec![])] {
        let report = judged_project(&states("draft, confirmed, cancelled", terminal, &commands));
        let mut found = messages(&report, "STATE-DEAD-END");
        found.sort();
        let want: Vec<String> = want.iter().map(|s| format!("集約 a.Order の状態 {s} から出る遷移がありません（終端の状態 terminal にも書かれていません）")).collect();
        assert_eq!(found, want, "terminal: [{terminal}]");
    }
}

#[test]
fn ac_0006_39_exit_from_a_terminal_state() {
    let report = judged_project(&states("draft, cancelled", "cancelled", &["name: cancel, from: [draft], to: cancelled", "name: reopen, from: [cancelled], to: draft"]));
    let found = of_law(&report, "STATE-DEAD-END");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity.name(), "error");
    assert!(found[0].message.ends_with("状態 cancelled は終端（terminal）と書かれていますが、操作 reopen で draft へ移る遷移があります"));
}

const DETAIL: &str = "spec/detail/x.md";

fn detail(sources: &str) -> String {
    format!("---\nformat: sdh/detail@1\nderives_from: {sources}\n---\n# x\n")
}

/// DETAIL-* だけで検査する案件。a には、名前で指せる要素がひととおりある。
fn detailed(content: &str) -> SpecProject {
    let body = format!("value_objects:\n  - {{ name: M }}\n{}events:\n  - {{ name: Done }}\npolicies:\n  - {{ id: POL-0001, name: Pol, statement: s, rationale: r }}\n", order(INVARIANT_1, "{ name: go }"));
    let contracts = "public_contracts:\n  - { name: api, kind: api, items: [{ name: n, description: d, data: d, change_risk: c }] }\n";
    with_laws(with_model(live(contracts), &body), "[DETAIL-*]").with(DETAIL, content)
}

const BAD_FORM: &str = "AI の領域の詳細の形が違います：";

#[test]
fn ac_0006_42_form_of_a_detail() {
    let only = |report: &Report| {
        let found: Vec<(String, &str)> = of_law(report, "DETAIL-REF").iter().map(|f| (f.message.clone(), f.severity.name())).collect();
        assert_eq!((found.len(), found[0].1), (1, "error"));
        found[0].0.strip_prefix(BAD_FORM).expect("形の誤りで始まる").to_string()
    };
    let mut unreadable = input_of(&detailed(&detail("[{ id: a, blob: x }]")));
    unreadable.details[0].sources = Err("読めない".into());
    assert_eq!(only(&judged(&unreadable)), "読めない");
    for (content, want) in [
        ("# x\n", "先頭に --- で囲んだ YAML（derives_from）が無い"),
        ("---\nformat: sdh/detail@1\n", "先頭の YAML が --- で閉じていない"),
        ("---\nformat: sdh/detail@2\nderives_from: [{ id: a, blob: x }]\n---\n", "format は sdh/detail@1 でなければならない"),
        ("---\nformat: sdh/detail@1\n---\n", "derives_from が無い（どの決定から導いたかが分からない詳細は置かない）"),
    ] {
        assert_eq!(only(&judged_project(&detailed(content))), want);
    }
    assert!(only(&judged_project(&detailed("---\nformat: [\n---\n"))).starts_with("先頭の YAML を読めない："));
}

#[test]
fn ac_0006_43_elements_that_do_not_exist() {
    let names = ["INV-0001", "Order", "M", "Done", "go", "a", "INV-0099", "a.Order", "api", "Pol"];
    let sources = names.map(|name| format!("{{ id: {name}, blob: x }}")).join(", ");
    let p = detailed(&detail(&format!("[{sources}]")).replace('\n', "\r\n")).with("spec/detail/sub/x.md", "YAML の無い文\n");
    let report = judged_project(&p);
    let mut found = messages(&report, "DETAIL-REF");
    let mut want = ["INV-0099", "a.Order", "api", "Pol"].map(|name| format!("AI の領域の詳細が、人の領域に無い要素 {name} を指しています"));
    found.sort();
    want.sort();
    assert_eq!(found, want);
}

/// git が計算する、ファイルの内容そのもののブロブ ID。
fn git_blob(w: &Workspace, path: &str) -> String {
    w.git(&["hash-object", "--no-filters", path])
}

#[test]
fn ac_0006_44_detail_older_than_the_spec() {
    let w = detailed(&detail("[]")).on_disk();
    w.init_git("a@example.com");
    let blob = git_blob(&w, MODEL);
    w.write(DETAIL, detail(&format!("[{{ id: INV-0001, blob: {blob} }}]")));
    assert_eq!(judged(&input_on_disk(w.path())).findings.len(), 0);
    w.write(MODEL, format!("# 注釈\n{}", w.read(MODEL)));
    let report = judged(&input_on_disk(w.path()));
    let found = of_law(&report, "DETAIL-STALE");
    assert_eq!((found.len(), found[0].severity.name()), (1, "warning"));
    assert!(found[0].message.contains(&format!("（INV-0001 のある {MODEL} が、詳細を書いた後に変わった）")));
    assert_eq!(found[0].trace, [DETAIL, MODEL]);
}

#[test]
fn ac_0006_45_line_endings() {
    let w = Workspace::empty();
    w.init_git("a@example.com");
    let text = String::from_utf8(detailed("").files().0[MODEL].clone()).unwrap();
    w.write("lf.yaml", &text).write("crlf.yaml", text.replace('\n', "\r\n"));
    for (blob, want) in [(git_blob(&w, "lf.yaml"), 0), (git_blob(&w, "crlf.yaml"), 0), ("0".repeat(40), 1)] {
        let p = detailed(&detail(&format!("[{{ id: INV-0001, blob: \"{blob}\" }}]"))).with(MODEL, &text.replace('\n', "\r\n"));
        let mut input = input_of(&p);
        // core.autocrlf が true のとき
        input.details = read_details(&input.spec, p.files(), true);
        assert_eq!(of_law(&judged(&input), "DETAIL-STALE").len(), want);
    }
}

#[test]
fn ac_0006_46_unreadable_source() {
    let mut input = input_of(&detailed(&detail("[{ id: INV-0001, blob: x }]")));
    assert_eq!(of_law(&judged(&input), "DETAIL-STALE").len(), 1);
    input.details[0].sources.as_mut().unwrap()[0].current.clear();
    assert!(judged(&input).findings.is_empty());
}

/// 審査の状態。記録があり、失効していれば理由と変わったファイルを持つ。
fn examined(stage: Stage, reason: &str, changed: &[&str]) -> SignoffState {
    let bundle = BundleName::of_stage(stage);
    SignoffState {
        record: Some(format!("spec/examinations/{bundle}.yaml")),
        bundle,
        kind: SignoffKind::Examination,
        status: if reason.is_empty() { SignoffStatus::Valid } else { SignoffStatus::Stale },
        reason: reason.into(),
        changed: changed.iter().map(|x| x.to_string()).collect(),
    }
}

fn signed(signoffs: Vec<SignoffState>) -> JudgeInput {
    JudgeInput { signoffs, ..input_of(&live("")) }
}

const FIELD_CHANGED: &str = "記録の後に変わったファイルがある：spec/field.yaml";

#[test]
fn ac_0006_47_signoff_of_changed_files() {
    let report = judged(&signed(vec![examined(Stage::Field, FIELD_CHANGED, &["spec/field.yaml"])]));
    let found = of_law(&report, "SIGNOFF-STALE");
    assert_eq!(messages(&report, "SIGNOFF-STALE"), [format!("工程成果物 field の審査が失効しています（{FIELD_CHANGED}）")]);
    assert_eq!((found[0].severity.name(), found[0].degree), ("warning", 1.0));
    assert_eq!(found[0].trace, ["spec/examinations/field.yaml"]);
    assert!(found[0].question.contains("sdh examine field"));
}

#[test]
fn ac_0006_48_signoff_after_a_stale_one() {
    let c = Confirming::new(&full_project());
    for name in ["field", "strategy"] {
        assert_eq!(c.run(APPROVER, &["examine", "-y", name], &reasons()).code, 0);
    }
    let stale = || {
        let (_, json) = checked(c.0.path());
        let of_law = |f: &&JsonValue| f.get("law").and_then(JsonValue::as_str) == Some("SIGNOFF-STALE");
        let one = |f: &JsonValue| (f.get("message").unwrap().as_str().unwrap().to_string(), f.get("degree").unwrap().as_f64().unwrap());
        listed(&json, "findings").iter().filter(of_law).map(one).collect::<Vec<_>>()
    };
    assert_eq!(stale(), []);
    c.0.write("spec/field.yaml", c.0.read("spec/field.yaml") + "# 注釈\n");
    let mut found = stale();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let want = [("field", FIELD_CHANGED, 1.0), ("strategy", "前の工程（field）の審査が有効でない", 0.0)];
    assert_eq!(found, want.map(|(name, reason, degree)| (format!("工程成果物 {name} の審査が失効しています（{reason}）"), degree)));
}

#[test]
fn ac_0006_49_signoffs_that_are_not_stale() {
    let missing = |stage| SignoffState { status: SignoffStatus::Missing, record: None, ..examined(stage, "", &[]) };
    let signoffs = vec![examined(Stage::Field, "", &[]), missing(Stage::Strategy), missing(Stage::Model), missing(Stage::Feature)];
    assert_eq!(of_law(&judged(&signed(signoffs)), "SIGNOFF-STALE").len(), 0);
}

/// しきい値のある目標と、測った値の案件。目標は 3 行目から 1 行に 1 つ。
fn measured(goals: &str, measurements: &[(&str, &str)]) -> SpecProject {
    let mut p = with_laws(live(""), "[THRESHOLD-CHANGE]").with(QUALITY, &format!("format: sdh/quality@1\ngoals:\n{goals}"));
    p = p.with("spec/operations.yaml", "format: sdh/operations@1\nitems:\n  - { id: OPS-0002, statement: s, measured_by: m, unit: \"%\", threshold: { min: 99.9 }, relates_to: [a] }\n");
    for (i, (target, value)) in measurements.iter().enumerate() {
        let id = format!("OBS-{:04}", i + 1);
        p = p.with(
            &format!("spec/observations/{id}.yaml"),
            &format!("format: sdh/observation@1\nid: {id}\ntitle: t\nsource: s\nmeasurements: [{{ target: {target}, value: {value} }}]\n"),
        );
    }
    p
}

const SECONDS: &str = "  - { id: QLT-0001, statement: s, measured_by: m, unit: 秒, threshold: { max: 2 }, rationale: r }\n";

fn close(actual: f64, want: f64) -> bool {
    (actual - want).abs() < 1e-9
}

#[test]
fn ac_0006_50_edge_of_a_threshold() {
    assert_eq!(judged_project(&measured(SECONDS, &[("QLT-0001", "2"), ("OPS-0002", "99.9")])).findings.len(), 0);
    let report = judged_project(&measured(SECONDS, &[("QLT-0001", "2.8"), ("OPS-0002", "99.5")]));
    let found = of_law(&report, "THRESHOLD-CHANGE");
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|f| f.severity.name() == "warning"));
    assert!(found[0].message.contains("測った値 2.8 秒が、QLT-0001 のしきい値（2 秒以下）を外れています") && close(found[0].degree, 0.8));
    assert!(found[1].message.contains("測った値 99.5%が、OPS-0002 のしきい値（99.9%以上）を外れています") && close(found[1].degree, 0.4));
    assert_eq!(found[0].trace, [at("spec/observations/OBS-0001.yaml", 2), at(QUALITY, 3)]);
    assert_eq!(found[1].trace, [at("spec/observations/OBS-0002.yaml", 2), at("spec/operations.yaml", 3)]);
    let both = judged_project(&measured(&SECONDS.replace("max: 2", "min: 1, max: 5"), &[("QLT-0001", "6")]));
    assert!(messages(&both, "THRESHOLD-CHANGE")[0].contains("しきい値（1〜5 秒）"));
}

#[test]
fn ac_0006_51_change_from_the_observation() {
    let p = || measured(SECONDS, &[("QLT-0001", "2.8")]);
    let requested = requesting(p(), "a").replacing(CHANGE, "sources: [s]", "sources: [OBS-0001]");
    assert_eq!(judged_project(&requested).findings.len(), 0);
    let report = judged_project(&p());
    assert_eq!((report.findings.len(), report.findings[0].severity.name()), (1, "warning"));
    assert_eq!(report.findings[0].trace[0], "spec/observations/OBS-0001.yaml:2");
}

#[test]
fn ac_0006_52_targets_that_are_not_judged() {
    let goals = "  - { id: QLT-0002, statement: s, rationale: r }\n  - { id: QLT-0003, statement: s, measured_by: m, rationale: r }\n  - { id: QLT-0004, statement: s, status: deprecated, measured_by: m, threshold: { max: 1 }, rationale: r }\n  - { id: QLT-0005, statement: s, status: deprecated, rationale: r }\n";
    let report = judged_project(&measured(goals, &[("OPS-0002", "99.9"), ("QLT-0004", "5"), ("QLT-0003", "1")]));
    assert!(report.findings.is_empty());
    let found: Vec<(&str, &str)> = report.unobserved.iter().map(|u| (u.what.as_str(), u.reason.as_str())).collect();
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|(what, reason)| what.contains("QLT-0002") && *reason == "測る手段（measured_by）が無い"));
    assert!(found.iter().any(|(what, reason)| what.contains("OBS-0003") && *reason == "目標にしきい値（threshold）が無いので、外れたかを判定できない"));
}

#[test]
fn ac_0006_59_changes_of_translations() {
    let translation = |id: &str| format!("{{ id: {id}, value: Money, source: raw, from: {{ x: 1 }}, to: {{ x: 1 }}, rationale: r }}");
    let project = |translations: &[String]| {
        live(&format!("relations:\n  - {{ id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier, translations: [{}] }}\n", translations.join(", ")))
    };
    let base = project(&[translation("TR-0001")]);
    let added = judged_from(&base, &project(&[translation("TR-0001"), translation("TR-0002")]));
    assert_eq!(of_law(&added, "SPEC-LIVE-CHANGE").len(), 0);
    let removed = judged_from(&base, &live(""));
    assert_eq!(messages(&removed, "SPEC-LIVE-CHANGE"), ["稼働中の REL-0001 が、変更要求なしに消えています", "稼働中の TR-0001 が、変更要求なしに消えています"]);
}

#[test]
fn ac_0006_60_names_in_affects() {
    // n を変えると、すべての要素が変わる
    let project = |n: &str| {
        let map = format!("relations:\n  - {{ id: REL-0001, status: live, upstream: a, downstream: b, pattern: customer-supplier, carries: [M], translations: [{{ id: TR-0001, value: M, source: raw, from: {{ x: {n} }}, to: {{ x: 1 }}, rationale: r }}] }}\n");
        let body = format!("value_objects:\n  - {{ name: M, convention: {{ x: {n} }} }}\naggregates:\n  - {{ name: Order, root: R{n}, invariants: [{{ id: INV-0001, statement: s{n}, rationale: r }}], commands: [{{ name: go, emits: [Done{n}] }}] }}\nevents:\n  - {{ name: Done, version: {n} }}\npolicies:\n  - {{ id: POL-0001, name: Pol, statement: s{n}, rationale: r }}\n");
        with_model(live(&map), &body).with("spec/flows/FLOW-0001.yaml", &format!("format: sdh/flow@1\nid: FLOW-0001\ntitle: t\nstatus: live\ncarries: M\nsteps: [{{ context: a }}, {{ context: b, via: REL-0001 }}]\nend_to_end: [{{ id: E2E-0001, statement: s, tolerance: {n}, rationale: r }}]\n"))
    };
    const ALL: [&str; 8] = ["E2E-0001", "INV-0001", "POL-0001", "TR-0001", "a.Done", "a.M", "a.Order", "a.Order.go"];
    let base = project("1");
    let cases: [(&str, &[&str]); 16] = [
        ("INV-0001", &["INV-0001"]),
        ("Order", &["a.Order", "INV-0001", "a.Order.go"]),
        ("a.Order", &["a.Order", "INV-0001", "a.Order.go"]),
        ("go", &["a.Order.go"]),
        ("M", &["a.M"]),
        ("a.M", &["a.M"]),
        ("Done", &["a.Done"]),
        ("a.Done", &["a.Done"]),
        ("POL-0001", &["POL-0001"]),
        ("Pol", &["POL-0001"]),
        ("TR-0001", &["TR-0001"]),
        ("REL-0001", &["TR-0001"]),
        ("E2E-0001", &["E2E-0001"]),
        ("FLOW-0001", &["E2E-0001"]),
        ("a.Order.go", &[]),
        ("a.Pol", &[]),
    ];
    for (name, allowed) in cases {
        let report = judged_from(&base, &requesting(project("2"), name));
        let mut found = messages(&report, "SPEC-LIVE-CHANGE");
        let mut want: Vec<String> = ALL.iter().filter(|e| !allowed.contains(e)).map(|e| format!("稼働中の {e} が、変更要求なしに変わっています")).collect();
        found.sort();
        want.sort();
        assert_eq!(found, want, "affects: [{name}]");
    }
}

#[test]
fn ac_0006_61_no_states() {
    let body = "aggregates:\n  - { name: Order, root: Order, commands: [{ name: confirm, from: [draft], to: confirmed }] }\n";
    let report = judged_project(&with_laws(with_model(live(""), body), "[STATE-*]"));
    let mut found = messages(&report, "STATE-UNDECLARED");
    found.sort();
    let mut want = [undeclared("操作 confirm の遷移元 draft"), undeclared("操作 confirm の遷移先 confirmed")];
    want.sort();
    assert_eq!(found, want);
    assert_eq!((report.findings.len(), report.unobserved.len()), (2, 0));
}

#[test]
fn ac_0006_63_unreadable() {
    let c = Confirming::new(&full_project());
    c.signed(SignoffKind::Examination, "field", AUTHOR, "2026-01-01T01:00:00Z");
    let check = || {
        let output = c.0.sdh(&["check", "--format", "json"]);
        println!("実際: 標準出力={}", output.stdout);
        (output.stdout.matches("SIGNOFF-STALE").count(), output.stdout.contains("\"examined\": true"))
    };
    assert_eq!(check(), (0, true));
    c.0.write("spec/examinations/field.yaml", "by: [\n");
    assert_eq!(check(), (0, false));
}
