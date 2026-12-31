//! 指摘を出すすべての法則の、gap とメッセージ・問い・位置。

use std::collections::BTreeMap;

use sdh::attestation::domain::environment_record::{EnvironmentRecord, EnvironmentRecords, RecordedContract, RecordedResult};
use sdh::attestation::domain::outcome::TestOutcome;
use sdh::foundation::domain::path::match_path;
use sdh::specification::domain::builtin_law::builtin_ids;
use sdh::specification::domain::principle::PrincipleId;
use sdh::verdict::domain::finding::{Finding, Severity};
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::domain::laws::polestar;
use sdh::verdict::domain::report::Report;

use super::super::support::code_project::{FIELD_FILE, code_project, go, go_tests};
use super::super::support::judging::{DetailTexts, Want, input_of, input_on_disk, judged, judged_from, judged_project};
use super::super::support::spec_project::SpecProject;
use super::super::support::{Workspace, repo_root};
use super::*;

const INNER: [&str; 9] = [
    "AC-TEST",
    "CARRIES-TYPE",
    "CONTEXT-BOUNDARY",
    "EXTERNAL-ACL-FIELDS",
    "GLOSSARY-CODE-NAME",
    "LAW-0001",
    "LAYER-DIRECTION",
    "MODEL-CODE-NAME",
    "POLESTAR-CLEAN",
];

/// 適合テストの案件と、そこで出ない法則の案件を判定し、法則ごとの指摘を集める。
fn findings_of_every_law() -> BTreeMap<String, Vec<Finding>> {
    let cases = std::fs::read_dir(repo_root().join("conformance/testdata/cases")).unwrap();
    let mut reports: Vec<Report> =
        cases.map(|case| judged(&input_on_disk(Workspace::from_case(case.unwrap().file_name().to_str().unwrap()).path()))).collect();
    let event = |version: u8| {
        let model = format!("events:\n  - {{ name: Done, version: {version}, published: true, fields: [{{ name: id, type: string }}] }}\n");
        with_laws(with_model(live(""), &model), "[SPEC-*, CONTRACT-VERSION]")
    };
    reports.push(judged_from(&event(2), &event(1)));
    reports.push(judged(&signed(vec![examined(Stage::Field, FIELD_CHANGED, &["spec/field.yaml"])])));
    reports.push(judged_project(&detailed(&detail("[{ id: INV-0099, blob: x }, { id: INV-0001, blob: x }]"))));
    reports.push(judged(&JudgeInput { environments: broken_environment(), ..input_of(&with_environment()) }));
    let principle = "format: sdh/principles@1\nprinciples:\n  - { id: PRN-0001, statement: s, rationale: r, stories: [STORY-0001], doubts: [] }\n";
    let spec = SpecProject::new().with("spec/principles.yaml", principle);
    reports.push(judged(&JudgeInput { confirmed_principles: vec![PrincipleId::new("PRN-0001")], ..input_of(&spec) }));
    let mut by_law: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for finding in reports.into_iter().flat_map(|report| report.findings) {
        by_law.entry(finding.law.clone()).or_default().push(finding);
    }
    by_law
}

/// 環境 linux を前提にする環境契約 1 件の案件。
fn with_environment() -> SpecProject {
    let p = code_project("[builtin/*]", &["go"], &["name: a"], &[]);
    let field = String::from_utf8(p.files().0[FIELD_FILE].clone()).unwrap();
    let contract = "environment_contracts: [{ id: ENV-0001, statement: s, used_in: [build], environments: [linux], breaks: b, verify: { by: test } }]\n";
    p.with(FIELD_FILE, &(field + contract))
}

/// [`with_environment`] の環境契約が崩れている記録。
fn broken_environment() -> EnvironmentRecords {
    let failed = RecordedResult { method: "test".into(), test: "TestX".into(), outcome: Some(TestOutcome::Fail), at: "2026-01-01T00:00:00Z".into(), ..Default::default() };
    let contract = RecordedContract { id: "ENV-0001".into(), statement: "s".into(), version: String::new(), results: vec![failed] };
    EnvironmentRecords::from([("linux".into(), Ok(EnvironmentRecord { environment: "linux".into(), contracts: vec![contract] }))])
}

#[test]
fn ac_0006_65_gap_of_every_law() {
    let by_law = findings_of_every_law();
    let missing: Vec<&str> = builtin_ids().chain(["LAW-0001"]).filter(|law| !by_law.contains_key(*law)).collect();
    assert_eq!(missing, Vec::<&str>::new(), "指摘の例が無い法則");
    let inner: Vec<&str> = by_law.iter().filter(|(law, _)| !match_path("LAW-000[2-9]", law)).filter(|(_, f)| f.iter().all(|f| f.gap.name() == "inner-gap")).map(|(law, _)| law.as_str()).collect();
    println!("実際: gap が inner-gap の法則={inner:?}");
    let inner: Vec<&str> = inner.into_iter().filter(|law| *law == "LAW-0001" || !law.starts_with("LAW-")).collect();
    assert_eq!(inner, INNER);
    assert!(by_law.values().flatten().all(|f| (f.gap.name() == "inner-gap") == (INNER.contains(&f.law.as_str()) || f.law.starts_with("LAW-"))));

    // 法則ごとに 1 件を、手本コードのファイルの位置に移す。AC-TEST は警告のものを使う
    let path = "src/a/domain/a.go";
    let on_polestar = |law: &str| {
        let found = &by_law[law];
        let finding = found.iter().find(|f| f.severity == Severity::Warning).unwrap_or(&found[0]);
        Finding { trace: vec![at(path, 3)], ..finding.clone() }
    };
    let others: Vec<Finding> = builtin_ids().filter(|law| *law != "POLESTAR-CLEAN").chain(["LAW-0001"]).map(on_polestar).collect();
    assert!(others.iter().any(|f| f.gap.name() == "inner-gap" && f.severity == Severity::Warning));
    let spec = SpecProject::new().with("spec/polestars.yaml", &format!("format: sdh/polestars@1\npolestars:\n  - {{ pattern: p, path: {path} }}\n")).spec();
    let found = polestar::check(&spec, &others);
    let mut laws: Vec<&str> = INNER.into_iter().filter(|law| found.iter().any(|f| f.message.contains(&format!(" が {law} に違反しています：")))).collect();
    laws.push("POLESTAR-CLEAN");
    println!("実際: POLESTAR-CLEAN={:?}", found.iter().map(|f| &f.message).collect::<Vec<_>>());
    assert_eq!((laws.as_slice(), found.len()), (&INNER[..], 8));
    assert!(found.iter().all(|f| f.severity == Severity::Error && f.law == "POLESTAR-CLEAN"));
}

#[test]
fn ac_0006_66_text_of_every_finding() {
    let texts = DetailTexts::read("FEAT-0006-LAW");
    type Values<'a> = &'a [&'a str];
    let check = |input: &JudgeInput, (law, part): (&'static str, &str), message: Values, question: Values, (severity, degree): (&'static str, f64), trace: &[String], facts: Vec<String>| {
        let (message, question) = texts.text(law, part, message, question);
        // 「<語>」「<語>」… の … は、語がまだ続くことを表す
        let [message, question] = [message, question].map(|t| t.replace("」…", "」"));
        let law = if law == "案件の法則" { "LAW-0001" } else { law };
        let gap = match law {
            "VISUAL-STALE" => "visual",
            _ if INNER.contains(&law) => "inner-gap",
            _ => "spec",
        };
        Want { law, gap, severity, degree, message, question, trace: trace.to_vec(), facts }.check(&judged(input));
    };
    const ERROR: (&str, f64) = ("error", 1.0);
    const WARNING: (&str, f64) = ("warning", 1.0);

    let p = with_model(live(""), "aggregates:\n  - name: Order\n    root: Order\n    invariants:\n      - { id: INV-0001, statement: s }\n");
    check(&input_of(&p), ("SPEC-RATIONALE", ""), &["aggregates[0].invariants[0]"], &[], ERROR, &[at(MODEL, 7)], vec![]);

    let base = with_model(live(""), &order(INVARIANT_1, "")).with(LIVE_FEATURE_FILE, LIVE_FEATURE);
    let from_base = |now: SpecProject| JudgeInput { base: Some(baseline(&base)), ..input_of(&now) };
    let changed = LIVE_FEATURE.replacen("then: t", "then: changed", 1);
    let now = from_base(with_model(live(""), &order(INVARIANT_1, "")).with(LIVE_FEATURE_FILE, &changed));
    let live_change = |part| ("SPEC-LIVE-CHANGE", part);
    check(&now, live_change("変わっています"), &[concat!("AC-", "0001-01-ONE")], &[], ERROR, &[at(LIVE_FEATURE_FILE, 8)], vec![]);
    let now = from_base(with_model(live(""), "").with(LIVE_FEATURE_FILE, LIVE_FEATURE));
    check(&now, live_change("消えています"), &["a.Order"], &[], ERROR, &[MODEL.into()], vec![]);
    let now = from_base(with_model(live(""), &order(INVARIANT_1, "{ name: go }")).with(LIVE_FEATURE_FILE, LIVE_FEATURE));
    check(&now, live_change("を追加"), &["a.Order", "a.Order.go"], &[], ERROR, &[MODEL.into()], vec![]);

    let blur = |ears: &str, touches: &str| input_of(&with_requirements(touched(), &[(ears, touches)]));
    let place = [at(FEATURE, 5)];
    check(&blur("e", ""), ("SPEC-BLUR", "touches が無いか"), &["REQ-0001-01"], &[], WARNING, &place, vec![]);
    let money = blur("e", "{ context: a, elements: [Money] }");
    check(&money, ("SPEC-BLUR", "値オブジェクト"), &["REQ-0001-01", "Money"], &["Money"], WARNING, &place, vec![]);
    check(&blur("x の後 y", TOUCHES_ORDER), ("SPEC-BLUR", "処理の順序"), &["REQ-0001-01"], &[], WARNING, &place, vec![]);
    let words = blur("速やかに、適切な", TOUCHES_ORDER);
    let shown = ["REQ-0001-01", "ears", "適切な", "速やかに"];
    check(&words, ("SPEC-BLUR", "検証できない語"), &shown, &["適切な", "速やかに"], WARNING, &place, vec![]);

    let input = input_of(&states("draft, confirmed", "closed", &["name: confirm, from: [draft], to: confirmd"]));
    let [declared, confirm, terminal] = [("has_states", ""), ("has_transition", "confirm"), ("has_terminal_states", "")].map(|(p, c)| state_fact(&input, p, c));
    let trace = [at(MODEL, 9), at(MODEL, 4)];
    let values = ["a.Order", "confirm", "遷移先", "confirmd"];
    check(&input, ("STATE-UNDECLARED", "の操作"), &values, &[], ERROR, &trace, vec![confirm.clone(), declared.clone()]);
    let trace = [at(MODEL, 7), at(MODEL, 4)];
    check(&input, ("STATE-UNDECLARED", "の終端の状態"), &["a.Order", "closed"], &[], ERROR, &trace, vec![terminal, declared.clone()]);
    check(&input, ("STATE-UNREACHABLE", ""), &["a.Order", "confirmed", "draft"], &[], ERROR, &[at(MODEL, 4)], vec![declared]);

    let commands = ["name: cancel, from: [draft], to: cancelled", "name: reopen, from: [cancelled], to: draft", "name: close, from: [draft], to: closed"];
    let input = input_of(&states("draft, cancelled, closed", "cancelled", &commands));
    let [declared, reopen, terminal] = [("has_states", ""), ("has_transition", "reopen"), ("has_terminal_states", "")].map(|(p, c)| state_fact(&input, p, c));
    let trace = [at(MODEL, 4), at(MODEL, 7)];
    check(&input, ("STATE-DEAD-END", "から出る遷移がありません"), &["a.Order", "closed"], &[], ERROR, &trace, vec![declared, terminal.clone()]);
    let trace = [at(MODEL, 10), at(MODEL, 7)];
    let values = ["a.Order", "cancelled", "reopen", "draft"];
    check(&input, ("STATE-DEAD-END", "と書かれていますが"), &values, &[], ERROR, &trace, vec![reopen, terminal]);

    let w = with_laws(live(""), "[VISUAL-STALE]").on_disk();
    w.write(".sdh/visual/a.ndjson", "\n{\n");
    let input = input_on_disk(w.path());
    check(&input, ("VISUAL-STALE", ""), &["JSON として読めない"], &[], ERROR, &[at(".sdh/visual/a.ndjson", 2)], vec![]);

    let p = detailed("---\nformat: sdh/detail@1\nderives_from: INV-0001\n---\n");
    let example = "先頭の YAML を読めない：yaml: unmarshal errors:\n  line 2: cannot unmarshal !!str `INV-0001` into []struct { ID string \"yaml:\\\"id\\\"\"; Blob string \"yaml:\\\"blob\\\"\" }";
    check(&input_of(&p), ("DETAIL-REF", "の形が違います"), &[example], &[], ERROR, &[DETAIL.into()], vec![]);
    let p = detailed(&detail("[{ id: INV-0099, blob: x }, { id: INV-0001, blob: x }]"));
    check(&input_of(&p), ("DETAIL-REF", "に無い要素"), &["INV-0099"], &["INV-0099"], ERROR, &[DETAIL.into()], vec![]);
    check(&input_of(&p), ("DETAIL-STALE", ""), &["INV-0001", MODEL], &[], WARNING, &[DETAIL.into(), MODEL.into()], vec![]);

    let input = signed(vec![examined(Stage::Field, FIELD_CHANGED, &["spec/field.yaml", "x"])]);
    let trace = ["spec/examinations/field.yaml".to_string()];
    check(&input, ("SIGNOFF-STALE", ""), &["field", "審査", FIELD_CHANGED], &["examine", "field"], ("warning", 2.0), &trace, vec![]);

    let input = input_of(&measured(SECONDS, &[("QLT-0001", "3.5")]));
    let trace = [at("spec/observations/OBS-0001.yaml", 2), at(QUALITY, 3)];
    let values = ["OBS-0001", "3.5 秒", "QLT-0001", "2 秒以下"];
    check(&input, ("THRESHOLD-CHANGE", ""), &values, &["OBS-0001", "<要素>"], ("warning", 1.5), &trace, vec![]);

    let input = input_on_disk(with_code().on_disk().path());
    let fact = |predicate: &str, source: &str| {
        let found: Vec<String> = input.observed.facts.iter().filter(|f| f.predicate() == predicate && f.source().as_str() == source).map(|f| f.id().to_string()).collect();
        assert_eq!(found.len(), 1, "{source} の {predicate}");
        found
    };
    let (domain, repository, other) = ("src/a/domain", "src/a/infrastructure", "src/b/domain");
    let [to_repository, to_other, use_of_type] = [3, 4, 6].map(|line| at("src/a/domain/a.go", line));
    let layer = fact("depends_on", &to_repository);
    check(&input, ("LAYER-DIRECTION", ""), &[domain, "infrastructure", repository], &[], ERROR, std::slice::from_ref(&to_repository), layer.clone());
    let trace = std::slice::from_ref(&to_other);
    check(&input, ("CONTEXT-BOUNDARY", ""), &[domain, "a", other, "b", "a", "b"], &["a", "b"], ERROR, trace, fact("depends_on", &to_other));
    let trace = [to_repository.clone(), at("spec/laws.yaml", 3)];
    check(&input, ("案件の法則", ""), &["LAW-0001", "題", domain, repository, "コード"], &["題"], ERROR, &trace, layer.clone());
    let (layer_message, _) = texts.text("LAYER-DIRECTION", "", &[domain, "infrastructure", repository], &[]);
    let values = ["aggregate", "src/a/domain/a.go", "LAYER-DIRECTION", &layer_message];
    check(&input, ("POLESTAR-CLEAN", ""), &values, &[], ERROR, std::slice::from_ref(&to_repository), layer);
    check(&input, ("MODEL-CODE-NAME", ""), &["集約", "Gone", "a"], &["Gone"], ERROR, &[at(MODEL, 4)], vec![]);
    check(&input, ("GLOSSARY-CODE-NAME", ""), &["語", "Nope", "a・b"], &["Nope"], ERROR, &[at("spec/strategic/glossary.yaml", 4)], vec![]);

    let related = input_on_disk(with_code().replacing(MAP, "name: b }\n", "name: b }\nrelations:\n  - { id: REL-0001, upstream: b, downstream: a, pattern: customer-supplier }\n").on_disk().path());
    let used = related.observed.facts.iter().find(|f| f.predicate() == "uses_type" && f.source().as_str() == use_of_type).unwrap().id().to_string();
    let values = [domain, "a", "src/b/domain.Money", "b", "Money", "a", "b", "Money"];
    check(&related, ("CARRIES-TYPE", ""), &values, &["Money", "b", "a", "a"], ERROR, &[use_of_type], vec![used]);

    let untested = |head: &str, tests: &[&str]| {
        let p = code_project("[AC-TEST]", &["go"], &["name: a"], &[]).feature("FEAT-0001", head).with("src/a/domain/a_test.go", &go_tests("domain", tests));
        JudgeInput { signoffs: vec![examined(Stage::Feature, "", &[])], ..input_on_disk(p.on_disk().path()) }
    };
    let (id, unknown) = (concat!("AC-", "0001-01"), concat!("AC-", "0009-01"));
    let (live_line, line) = ([at(FEATURE, 8)], [at(FEATURE, 7)]);
    check(&untested("status: live\n", &[]), ("AC-TEST", "は本番で動いている"), &[id, "FEAT-0001"], &[id], ERROR, &live_line, vec![]);
    let input = untested("", &["0009_01_X"]);
    check(&input, ("AC-TEST", "は承認済み"), &[id, "FEAT-0001"], &[id], WARNING, &line, vec![]);
    let test = input.observed.facts.iter().find(|f| f.predicate() == "tested_by").unwrap();
    let values = [concat!("Test", "AC_0009_01_X"), unknown];
    check(&input, ("AC-TEST", "を指しています"), &values, &[unknown], WARNING, &[at("src/a/domain/a_test.go", 3)], vec![test.id().to_string()]);
    check(&untested("", &[]), ("AC-TEST", "テストから"), &[], &[], WARNING, &["spec/field.yaml".into()], vec![]);

    assert_eq!(texts.unused().into_iter().collect::<Vec<_>>(), Vec::<&str>::new());
}

/// 手本コード src/a/domain/a.go が、別の層（3 行目）と、関係の無いコンテキスト b（4 行目）に依存し、b の型を使う（6 行目）案件。
fn with_code() -> SpecProject {
    let law = "  - { id: LAW-0001, title: 題, rationale: r, forbid: { kind: relation, subject: { context: a }, predicate: depends_on, object: { layer: infrastructure } } }\n";
    let p = code_project("[builtin/*, project/*]", &["go"], &["name: a", "name: b"], &[]);
    with_model(p, "aggregates:\n  - { name: Gone, root: Gone }\n")
        .with("spec/laws.yaml", &format!("format: sdh/laws@1\nlaws:\n{law}"))
        .with("spec/polestars.yaml", "format: sdh/polestars@1\npolestars:\n  - { pattern: aggregate, path: src/a/domain/a.go }\n")
        .with("spec/strategic/glossary.yaml", "format: sdh/glossary@1\nterms:\n  - term: 語\n    code_name: Nope\n")
        .with("src/a/domain/a.go", &go("domain", &["src/a/infrastructure", "src/b/domain"], "\ntype A struct{ m domain.Money }\n"))
        .with("src/a/infrastructure/r.go", &go("infrastructure", &[], ""))
        .with("src/b/domain/b.go", &go("domain", &[], "type Money struct{}\n"))
}
