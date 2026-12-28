//! 判定の結果の文字・JSON・SARIF。

use sdh::foundation::domain::json::{JsonValue, compact};
use sdh::foundation::domain::json_read;
use sdh::observation::domain::unobserved::Unobserved;
use sdh::specification::domain::builtin_law::builtin_title;
use sdh::specification::domain::project_law::Laws;
use sdh::verdict::domain::finding::{AppliedWaiver, DecisionRef, Finding};
use sdh::verdict::domain::law::LawOutcome;
use sdh::verdict::domain::report::Report;
use sdh::verdict::presentation::{exit_code, report_json, report_sarif, report_text};

use super::super::support::Workspace;
use super::super::support::judging::{input_of, input_on_disk, judged};
use super::super::support::spec_project::SpecProject;
use super::{BLURRED_THEN, FEATURE, blurred, ears_waiver, error, reported, waived, warning, with_findings};
use sdh::verdict::domain::input::JudgeInput;

fn text(report: &Report) -> String {
    let text = report_text::text(report);
    println!("実際: 文字の出力={text}");
    text
}

fn json(report: &Report) -> JsonValue {
    let json = report_json::json(report);
    println!("実際: JSON={json}");
    json_read::parse(&json).unwrap()
}

fn sarif(report: &Report, laws: Option<&Laws>) -> JsonValue {
    let sarif = report_sarif::sarif(report, laws, "0.9.19");
    println!("実際: SARIF={sarif}");
    json_read::parse(&sarif).unwrap()
}

/// `runs/0/results` のように、項目の名前と番号でたどる。無ければ None。
fn found<'a>(value: &'a JsonValue, path: &str) -> Option<&'a JsonValue> {
    path.split('/').try_fold(value, |value, key| match key.parse::<usize>() {
        Ok(index) => value.as_array()?.get(index),
        Err(_) => value.get(key),
    })
}

fn string<'a>(value: &'a JsonValue, path: &str) -> &'a str {
    found(value, path).and_then(JsonValue::as_str).unwrap_or_else(|| panic!("{path} が無い"))
}

fn count(value: &JsonValue, path: &str) -> usize {
    found(value, path).and_then(JsonValue::as_array).unwrap_or_else(|| panic!("{path} が無い")).len()
}

fn keys(value: &JsonValue) -> Vec<&str> {
    let JsonValue::Object(items) = value else { panic!("{value:?}") };
    items.iter().map(|(key, _)| key.as_str()).collect()
}

fn decided(mut finding: Finding, rejected: &[(&str, &str)]) -> Finding {
    let rejected = rejected.iter().map(|(option, reason)| (option.to_string(), reason.to_string())).collect();
    finding.decisions = vec![DecisionRef { id: "ADR-0001".into(), title: "t".into(), at: "spec/decisions/ADR-0001.md:3".into(), rejected }];
    finding
}

fn accepted(mut finding: Finding, until: &str, expired: bool) -> Finding {
    finding.waiver = Some(AppliedWaiver { until: until.into(), expired });
    finding
}

#[test]
fn ac_0005_01_fail() {
    let findings = vec![error("SPEC-ID", "e", "x.yaml:1"), warning("SPEC-BLUR", "w", "x.yaml:2")];
    let report = reported(LawOutcome { findings, unobserved: vec![Unobserved::new("x", "y")], ..Default::default() });
    println!("実際: 終了コード={}", exit_code(report.verdict));
    assert_eq!(string(&json(&report), "verdict"), "fail");
    assert_eq!(exit_code(report.verdict), 1);
}

#[test]
fn ac_0005_07_text_of_a_waived_warning() {
    let text = text(&waived(&blurred(), vec![ears_waiver("")], None));
    let lines: Vec<&str> = text.lines().collect();
    let line = |start: String| {
        let at: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with(&start)).collect();
        assert_eq!(at.len(), 1, "{start}");
        at[0]
    };
    let waived = line(format!("[警告・受容済み] SPEC-BLUR {FEATURE}:5"));
    let open = line(format!("[警告] SPEC-BLUR {FEATURE}:10"));
    assert!(lines[open].ends_with(BLURRED_THEN));
    assert_eq!(lines.get(waived + 1).copied().unwrap_or(""), "");
    assert!(lines[open + 1].starts_with("  問い: "));
}

#[test]
fn ac_0005_12_text_of_a_deadline() {
    let on = |today| text(&waived(&blurred(), vec![ears_waiver("2026-06-30")], Some(today)));
    let after = |text: &str, start: &str| {
        let mut lines = text.lines().skip_while(|line| !line.starts_with(start));
        assert!(lines.next().is_some(), "{start}");
        lines.next().unwrap_or("").to_string()
    };
    assert_eq!(after(&on("2026-06-30"), "[警告・受容済み（見直しの期限 2026-06-30）]"), "");
    assert!(after(&on("2026-07-01"), "[警告・受容の期限切れ（見直しの期限 2026-06-30）]").starts_with("  問い: "));
}

#[test]
fn ac_0005_26_lines_of_the_text() {
    let findings = vec![error("SPEC-ID", "e", "x.yaml:1"), Finding::warning("SPEC-BLUR", "w".into(), "q2")];
    let unobserved = ["x1", "x2", "x3"].map(|what| Unobserved::new(what, "y")).to_vec();
    let outcome = LawOutcome { findings, unobserved, assumptions: vec!["a".into(), "b".into()], ..Default::default() };
    let head = "結果: 不合格（fail）\n\n[エラー] SPEC-ID x.yaml:1  e\n  問い: q\n\n[警告] SPEC-BLUR w\n  問い: q2\n";
    let counts = "\n未観測 3 件、仮定 2 件（内容は --format json で見られます）\n";
    let report = reported(outcome);
    assert_eq!(text(&report), format!("{head}{counts}"));
    let compared = report.compared_with("HEAD", &[], &[]);
    assert_eq!(text(&compared), format!("{head}\n基点 HEAD と比較して：解消 0 件、新規 2 件、継続 0 件\n{counts}"));
    assert!(text(&reported(LawOutcome::default())).starts_with("結果: 合格（pass）\n"));
    let boundary = reported(LawOutcome { assumptions: vec!["a".into()], ..Default::default() });
    assert!(text(&boundary).starts_with("結果: 条件付きの合格（pass_with_boundary）\n"));
}

/// 指摘・未観測・仮定が無い案件の結果。
fn clean() -> Report {
    let p = SpecProject::new().with("spec/field.yaml", "format: sdh/field@1\ncontexts: [main]\nlaws: [SPEC-SCHEMA]\n");
    judged(&input_of(&p))
}

#[test]
fn ac_0005_28_no_count() {
    assert_eq!(text(&clean()), "結果: 合格（pass）\n");
}

#[test]
fn ac_0005_29_items_of_the_json() {
    let top = ["verdict", "field", "findings", "unobserved", "assumptions", "non_claims"];
    let without_base = json(&clean());
    assert_eq!(keys(&without_base), top);
    for list in ["findings", "unobserved", "assumptions"] {
        assert_eq!(count(&without_base, list), 0, "{list}");
    }
    assert_eq!(keys(&json(&clean().compared_with("HEAD", &[], &[]))), [&top[..], &["comparison"]].concat());
}

#[test]
fn ac_0005_30_items_of_a_finding() {
    let mut with_counterexample = error("SPEC-ID", "e2", "x.yaml:2");
    with_counterexample.counterexample = Some(JsonValue::object([("a", JsonValue::Int(1))]));
    let result = json(&reported(with_findings(vec![error("SPEC-ID", "e", "x.yaml:1"), with_counterexample])));
    let plain = ["law", "gap", "severity", "degree", "strength", "message", "question", "facts", "trace"];
    assert_eq!(keys(found(&result, "findings/0").unwrap()), plain);
    assert_eq!(keys(found(&result, "findings/1").unwrap()), [&plain[..7], &["counterexample"], &plain[7..]].concat());
}

#[test]
fn ac_0005_33_same_bytes() {
    let outputs: Vec<String> = [0, 1]
        .iter()
        .flat_map(|_| {
            let w = Workspace::from_case("10-code-inner");
            [0, 1].map(|_| report_json::json(&judged(&JudgeInput { today: Some("2026-07-01".into()), ..input_on_disk(w.path()) })))
        })
        .collect();
    println!("実際: 出力の長さ={:?}", outputs.iter().map(String::len).collect::<Vec<_>>());
    assert_eq!(outputs.len(), 4);
    assert!(outputs.iter().all(|output| *output == outputs[0]));
}

#[test]
fn ac_0005_34_result_of_the_sarif() {
    let law = Finding::error("LAW-0001", "m".into(), "q").at(["src/a.go:3", "spec/laws.yaml:2", "spec/flows/FLOW-0001.yaml"]);
    let report = reported(with_findings(vec![law]));
    let sarif = sarif(&report, None);
    assert_eq!(string(&sarif, "version"), "2.1.0");
    let result = found(&sarif, "runs/0/results/0").unwrap();
    assert_eq!((string(result, "ruleId"), string(result, "level")), ("LAW-0001", "error"));
    assert!(string(result, "message/text").contains("問い：q"));
    let place = |path: &str| {
        let place = found(result, path).unwrap();
        (string(place, "physicalLocation/artifactLocation/uri").to_string(), found(place, "physicalLocation/region").map(compact))
    };
    assert_eq!((count(result, "locations"), count(result, "relatedLocations")), (1, 2));
    assert_eq!(place("locations/0"), ("src/a.go".to_string(), Some("{\"startLine\":3}".to_string())));
    assert_eq!(place("relatedLocations/0"), ("spec/laws.yaml".to_string(), Some("{\"startLine\":2}".to_string())));
    assert_eq!(place("relatedLocations/1"), ("spec/flows/FLOW-0001.yaml".to_string(), None));
    assert_eq!(exit_code(report.verdict), 1);
}

const PROJECT_LAWS: &str = "format: sdh/laws@1\nlaws:\n  - { id: LAW-0001, title: 案件の題, rationale: r, forbid: { kind: relation, subject: { context: a }, predicate: depends_on } }\n";

#[test]
fn ac_0005_35_rules_of_the_sarif() {
    let spec = SpecProject::new().with("spec/laws.yaml", PROJECT_LAWS).spec();
    let findings = vec![warning("SPEC-BLUR", "m", "x.yaml:1"), error("LAW-0001", "m", "x.go:1"), warning("SPEC-BLUR", "n", "x.yaml:2")];
    let sarif = sarif(&reported(with_findings(findings)), spec.laws.as_ref().map(|laws| &laws.value));
    let rules = found(&sarif, "runs/0/tool/driver/rules").unwrap().as_array().unwrap();
    let rules: Vec<(&str, &str)> = rules.iter().map(|rule| (string(rule, "id"), string(rule, "shortDescription/text"))).collect();
    let blur = "仕様が曖昧でないか（順序の言葉・検証できない語）";
    assert_eq!(builtin_title("SPEC-BLUR"), Some(blur));
    assert_eq!(rules, [("LAW-0001", "案件の題"), ("SPEC-BLUR", blur)]);
    for result in found(&sarif, "runs/0/results").unwrap().as_array().unwrap() {
        let index = result.get("ruleIndex").and_then(JsonValue::as_f64).unwrap() as usize;
        assert_eq!(rules[index].0, string(result, "ruleId"));
    }
}

#[test]
fn ac_0005_36_waived_warning_in_the_sarif() {
    let findings = vec![accepted(warning("SPEC-BLUR", "m", "x.yaml:1"), "", false)];
    let sarif = sarif(&reported(LawOutcome { findings, unobserved: vec![Unobserved::new("x", "y")], ..Default::default() }), None);
    let part = |path: &str| compact(found(&sarif, path).unwrap());
    assert_eq!(part("runs/0/results/0/suppressions"), r#"[{"kind":"external","status":"accepted"}]"#);
    let notes = "runs/0/invocations/0/toolExecutionNotifications";
    assert_eq!(part(notes), r#"[{"level":"note","message":{"text":"未観測：x（y）"}}]"#);
    assert_eq!(keys(found(&sarif, "runs/0/properties").unwrap()), ["verdict", "assumptions", "non_claims"]);
}

#[test]
fn ac_0005_39_text_of_a_decision() {
    let shown = |rejected: &[(&str, &str)]| text(&reported(with_findings(vec![decided(error("SPEC-ID", "e", "x.yaml:1"), rejected)])));
    let decision = "  設計判断 ADR-0001「t」（spec/decisions/ADR-0001.md:3）";
    assert!(shown(&[("x", "y")]).ends_with(&format!("  問い: q\n{decision}。選ばなかった案：x（y）\n")));
    assert!(shown(&[]).ends_with(&format!("  問い: q\n{decision}\n")));
}

#[test]
fn ac_0005_44_sarif_has_no_comparison() {
    let on = |law: &str, message: &str, at: &str, fact: &super::Fact| Finding { facts: vec![fact.id().clone()], ..error(law, message, at) };
    let fact = super::dependency("a", "b");
    let before = [on("CONTEXT-BOUNDARY", "gone", "src/a.go:3", &fact), error("SPEC-ID", "kept", "x.yaml:1")];
    let report = reported(with_findings(vec![on("LAW-0001", "added", "src/a.go:3", &fact), before[1].clone()])).compared_with("HEAD", &before, &[]);
    let comparison = report.comparison.as_ref().unwrap();
    assert_eq!((comparison.new.len(), comparison.resolved.len(), comparison.interference.len()), (1, 1, 1));
    let sarif = sarif(&report, None);
    assert_eq!(count(&sarif, "runs/0/results"), 2);
    let written = compact(&sarif);
    for absent in ["gone", "comparison", "resolved", "continued", "interference", "HEAD", "\"field\"", "examined"] {
        assert!(!written.contains(absent), "{absent}");
    }
    assert_eq!(keys(found(&sarif, "runs/0").unwrap()), ["tool", "invocations", "results", "properties"]);
}

#[test]
fn ac_0005_45_items_of_the_sarif() {
    let findings = vec![
        decided(error("SPEC-ID", "e", "x.yaml:1"), &[]),
        accepted(warning("SPEC-BLUR", "w1", "x.yaml:2"), "2999-12-31", false),
        accepted(warning("SPEC-BLUR", "w2", "x.yaml:3"), "2026-06-30", true),
    ];
    let sarif = sarif(&reported(with_findings(findings)), None);
    assert_eq!(string(&sarif, "$schema"), "https://json.schemastore.org/sarif-2.1.0.json");
    let driver = found(&sarif, "runs/0/tool/driver").unwrap();
    assert_eq!((string(driver, "name"), string(driver, "version")), ("sdh", "0.9.19"));
    assert_eq!(compact(found(&sarif, "runs/0/invocations").unwrap()), r#"[{"executionSuccessful":true}]"#);
    let properties = |index: usize| keys(found(&sarif, &format!("runs/0/results/{index}/properties")).unwrap());
    let always = ["gap", "degree", "strength"];
    assert_eq!(properties(0), [&always[..], &["decisions"]].concat());
    assert_eq!(properties(1), [&always[..], &["accepted_until"]].concat());
    assert_eq!(properties(2), [&always[..], &["accepted_until", "acceptance_expired"]].concat());
    let first = found(&sarif, "runs/0/results/0").unwrap();
    assert!(first.get("relatedLocations").is_none());
    assert!(string(first, "message/text").lines().last().unwrap().starts_with("設計判断 ADR-0001"));
}
