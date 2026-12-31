//! FEAT-0005-JUDGE の受入テスト：判定と報告。

use sdh::foundation::domain::digest::sha256_labeled;
use sdh::foundation::domain::json::JsonValue;
use sdh::observation::domain::fact::{Evidence, Fact, FactKind, Origin, SourceLocation};
use sdh::observation::domain::unobserved::Unobserved;
use sdh::specification::domain::bundle::{BundleName, Stage};
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffState, SignoffStatus, WaiverEntry};
use sdh::verdict::domain::decision_link::link_decisions;
use sdh::verdict::domain::finding::{Finding, Strength, WaiverKey};
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::domain::law::{ALWAYS_ON, LawOutcome};
use sdh::verdict::domain::report::{FieldInfo, Report};
use sdh::verdict::domain::waiver::apply_waivers;
use sdh::verdict::presentation::{exit_code, report_json};

use super::support::judging::{input_of, input_on_disk, judged, judged_project, lines, of_law};
use super::support::spec_project::{FIELD, SpecProject};
use super::support::{Workspace, repo_file, repo_root, since_baseline};

mod commands;
mod comparing;
mod output;

const FEATURE: &str = "spec/features/FEAT-0001.yaml";
const MODEL: &str = "spec/contexts/main/model.yaml";
const LAWS: &str = "laws: [builtin/*, project/*]";

fn warning(law: &str, message: &str, at: &str) -> Finding {
    Finding::warning(law, message.into(), "q").at([at])
}

fn error(law: &str, message: &str, at: &str) -> Finding {
    Finding::error(law, message.into(), "q").at([at])
}

fn reported(outcome: LawOutcome) -> Report {
    let report = Report::new(FieldInfo::default(), outcome, vec![]);
    println!("実際: 合否={} 指摘={:#?}", report.verdict.name(), lines(&report.findings.iter().collect::<Vec<_>>()));
    report
}

fn with_findings(findings: Vec<Finding>) -> LawOutcome {
    LawOutcome { findings, ..Default::default() }
}

#[test]
fn ac_0005_02_pass_with_boundary() {
    let of = |strength| with_findings(vec![Finding { strength, ..warning("SPEC-BLUR", "m", "x.yaml:1") }]);
    let outcomes = [
        LawOutcome { unobserved: vec![Unobserved::new("x", "y")], ..Default::default() },
        LawOutcome { assumptions: vec!["x".into()], ..Default::default() },
        of(Strength::Assumed),
        of(Strength::Visual),
    ];
    for outcome in outcomes {
        let verdict = reported(outcome).verdict;
        assert_eq!((verdict.name(), exit_code(verdict)), ("pass_with_boundary", 0));
    }
}

#[test]
fn ac_0005_03_pass() {
    for findings in [vec![], vec![warning("SPEC-BLUR", "m", "x.yaml:1")]] {
        let verdict = reported(with_findings(findings)).verdict;
        assert_eq!((verdict.name(), exit_code(verdict)), ("pass", 0));
    }
}

/// field の審査。記録の後に spec/field.yaml が変わっていれば失効している。
fn field_examination(status: SignoffStatus) -> SignoffState {
    let changed = if status == SignoffStatus::Stale { vec!["spec/field.yaml".to_string()] } else { vec![] };
    SignoffState {
        bundle: BundleName::of_stage(Stage::Field),
        kind: SignoffKind::Examination,
        status,
        reason: if changed.is_empty() { String::new() } else { "記録の後に変わったファイルがある：spec/field.yaml".into() },
        record: Some("spec/examinations/field.yaml".into()),
        changed,
    }
}

#[test]
fn ac_0005_04_laws_that_always_run() {
    let p = SpecProject::new()
        .replacing("spec/field.yaml", LAWS, "laws: [LAYER-DIRECTION]")
        .with(MODEL, "format: sdh/model@1\ncontext: main\naggregates:\n  - { name: Order, root: Order, invariants: [{ id: INV-0001, statement: s }] }\n");
    let report = judged(&JudgeInput { signoffs: vec![field_examination(SignoffStatus::Stale)], ..input_of(&p) });
    assert_eq!(of_law(&report, "SPEC-RATIONALE")[0].severity.name(), "error");
    assert_eq!(of_law(&report, "SIGNOFF-STALE")[0].severity.name(), "warning");
    let mut always = ALWAYS_ON.to_vec();
    let mut want = vec!["SPEC-SCHEMA", "SPEC-ID", "SPEC-RATIONALE", "SIGNOFF-STALE", "EXTERNAL-SNAPSHOT", "EXTERNAL-ACL-FIELDS", "EXTERNAL-PUBLISHED", "EXTERNAL-REFRESH", "ENV-ASSUMPTION"];
    // FEAT-0X9RWDCN（原則）と判定の方針で足した法則。AC-0005-04 の文の「9 つ」には入っていない
    want.push("PRINCIPLE-UNCHECKED");
    always.sort();
    want.sort();
    assert_eq!(always, want);
}

#[test]
fn ac_0005_05_patterns_of_laws() {
    for (laws, want) in [("[SPEC-*]", 0), ("[SPEC-*, THRESHOLD-CHANGE]", 1), ("[builtin/*]", 1), ("[builtin/THRESHOLD-*]", 1)] {
        let p = SpecProject::new()
            .replacing("spec/field.yaml", LAWS, &format!("laws: {laws}"))
            .with("spec/strategic/quality.yaml", "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: s, measured_by: m, unit: 秒, threshold: { max: 2 }, rationale: r }\n")
            .with("spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: t\nsource: s\nmeasurements: [{ target: QLT-0001, value: 2.8 }]\n");
        let report = judged_project(&p);
        let found = of_law(&report, "THRESHOLD-CHANGE");
        assert_eq!(found.len(), want, "{laws}");
        assert!(found.iter().all(|f| f.severity.name() == "warning"));
    }
}

/// 検証できない語が ears と then に 1 つずつある案件。要求は 5 行目、受入基準は 10 行目。
fn blurred() -> SpecProject {
    let model = "format: sdh/model@1\ncontext: main\naggregates: [{ name: Order, root: Order }]\n";
    SpecProject::new().with(MODEL, model).with(
        FEATURE,
        "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - id: REQ-0001-01\n    ears: 適切に\n    rationale: r\n    touches: { context: main, elements: [Order] }\nacceptance:\n  - { id: AC@0001-01, requirement: REQ-0001-01, given: g, when: w, then: 適切に }\n",
    )
}

const BLURRED_EARS: &str = "REQ-0001-01：ears に、検証できない語があります（「適切に」）";
const BLURRED_THEN: &str = concat!("AC-", "0001-01：then に、検証できない語があります（「適切に」）");

fn waiver(law: &str, at: &str, message: &str, until: &str) -> WaiverEntry {
    WaiverEntry { key: WaiverKey::new(law, at, message), reason: "r".into(), until: until.into() }
}

/// ears の警告の受容。
fn ears_waiver(until: &str) -> WaiverEntry {
    waiver("SPEC-BLUR", &format!("{FEATURE}:5"), BLURRED_EARS, until)
}

fn waived(p: &SpecProject, waivers: Vec<WaiverEntry>, today: Option<&str>) -> Report {
    judged(&JudgeInput { waivers: Ok(waivers), today: today.map(str::to_string), ..input_of(p) })
}

#[test]
fn ac_0005_08_waiver_of_another_text() {
    let accepted = |report: &Report| report.findings.iter().filter(|f| f.is_accepted()).count();
    let entry = || ears_waiver("");
    assert_eq!(accepted(&waived(&blurred(), vec![entry()], None)), 1);
    let two_words = blurred().replacing(FEATURE, "ears: 適切に", "ears: 適切に、速やかに");
    let text = String::from_utf8(sdh_file(&blurred(), FEATURE)).unwrap();
    let moved = blurred().with(FEATURE, &format!("# 注釈\n{text}"));
    let other_law = waiver("SPEC-ID", &format!("{FEATURE}:5"), BLURRED_EARS, "");
    for (p, entry) in [(two_words, entry()), (moved, entry()), (blurred(), other_law)] {
        let report = waived(&p, vec![entry], None);
        assert_eq!(of_law(&report, "SPEC-BLUR").len(), 2);
        assert_eq!(accepted(&report), 0);
        assert!(report.findings.iter().all(|f| f.waiver.is_none()));
    }
}

fn sdh_file(p: &SpecProject, path: &str) -> Vec<u8> {
    p.files().0[path].clone()
}

#[test]
fn ac_0005_09_waiver_of_an_error() {
    let without_place = Finding::warning("SPEC-BLUR", "m".into(), "q");
    let mut outcome = with_findings(vec![error("SPEC-ID", "e", "x.yaml:1"), without_place]);
    apply_waivers(&Ok(vec![waiver("SPEC-ID", "x.yaml:1", "e", ""), waiver("SPEC-BLUR", "", "m", "")]), None, &mut outcome);
    let report = reported(outcome);
    assert!(report.findings.iter().all(|f| !f.is_accepted() && f.waiver.is_none()));
    assert_eq!(report.verdict.name(), "fail");
}

/// ears の警告の、受容済みか・期限・期限切れか。
fn state_of_ears(report: &Report) -> (bool, String, bool) {
    let found = of_law(report, "SPEC-BLUR").into_iter().find(|f| f.message == BLURRED_EARS).unwrap();
    let applied = found.waiver.clone().unwrap();
    (found.is_accepted(), applied.until, applied.expired)
}

#[test]
fn ac_0005_11_last_day_of_a_waiver() {
    let on = |today| waived(&blurred(), vec![ears_waiver("2999-12-31")], Some(today));
    let (last, next) = (on("2999-12-31"), on("3000-01-01"));
    assert_eq!(state_of_ears(&last), (true, "2999-12-31".into(), false));
    assert_eq!(state_of_ears(&next), (false, "2999-12-31".into(), true));
    assert_eq!([&last, &next].map(|report| exit_code(report.verdict)), [0, 0]);
}

#[test]
fn ac_0005_13_today_is_not_given() {
    let p = blurred().replacing(FEATURE, "then: 適切に }\n", "then: 適切に }\n  - { id: AC@0001-02, requirement: REQ-0001-01, given: g, when: w, then: 適切に }\n");
    let entries = vec![
        ears_waiver("2026-06-30"),
        waiver("SPEC-BLUR", &format!("{FEATURE}:10"), BLURRED_THEN, "2026-06-30"),
        waiver("SPEC-BLUR", &format!("{FEATURE}:11"), &BLURRED_THEN.replace("0001-01", "0001-02"), ""),
    ];
    let report = waived(&p, entries, None);
    assert_eq!(of_law(&report, "SPEC-BLUR").iter().filter(|f| f.is_accepted()).count(), 3);
    let want = Unobserved::new("受容の見直しの期限（2 件）", "今日の日付（--today）が渡されていないので、期限を過ぎたかを確認していない");
    assert_eq!(report.unobserved.iter().filter(|u| **u == want).count(), 1);
}

#[test]
fn ac_0005_14_two_waivers_of_the_same_warning() {
    for (second, want) in [("2026-12-31", "2026-12-31"), ("", "")] {
        let mut entries = vec![ears_waiver("2026-06-30"), ears_waiver(second)];
        for _ in 0..2 {
            let report = waived(&blurred(), entries.clone(), Some("2026-07-01"));
            assert_eq!(state_of_ears(&report), (true, want.to_string(), false));
            entries.reverse();
        }
    }
}

#[test]
fn ac_0005_27_order_of_findings() {
    let report = reported(with_findings(vec![
        warning("SPEC-BLUR", "m", "x.yaml:2"),
        error("SPEC-ID", "m", "x.yaml:10"),
        error("SPEC-ID", "n", "x.yaml:9"),
        error("SPEC-ID", "m", "x.yaml:9"),
        error("AC-TEST", "m", "z.yaml:1"),
    ]));
    let found: Vec<(&str, &str, &str)> = report.findings.iter().map(|f| (f.law.as_str(), f.trace[0].as_str(), f.message.as_str())).collect();
    let want = [("AC-TEST", "z.yaml:1", "m"), ("SPEC-ID", "x.yaml:9", "m"), ("SPEC-ID", "x.yaml:9", "n"), ("SPEC-ID", "x.yaml:10", "m"), ("SPEC-BLUR", "x.yaml:2", "m")];
    assert_eq!(found, want);
}

#[test]
fn ac_0005_31_field_of_the_report() {
    let field = "format: sdh/field@1\ncontexts: [b, a]\nlaws: [SPEC-*]\nout_of_field: [{ item: 外部, reason: 見られない }]\n";
    let p = SpecProject::new().with("spec/field.yaml", field).with("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts: [{ name: a }, { name: b }]\n");
    let report = judged(&JudgeInput { signoffs: vec![field_examination(SignoffStatus::Valid)], ..input_of(&p) });
    println!("実際: field={:?} non_claims={:?}", report.field, report.non_claims);
    assert_eq!((report.field.examined, report.field.approved), (true, false));
    assert_eq!(report.field.digest, sha256_labeled(field.as_bytes()));
    assert_eq!(report.field.digest.strip_prefix("sha256:").unwrap().len(), 64);
    assert_eq!(report.field.contexts, ["a", "b"]);
    assert_eq!(report.non_claims.last().unwrap(), "検査対象外：外部（見られない）");
}

#[test]
fn ac_0005_32_what_is_not_claimed() {
    let report = judged_project(&SpecProject::new().with("spec/field.yaml", FIELD));
    println!("実際: non_claims={:?}", report.non_claims);
    let want = ["振る舞いが正しいこと", "テストの内容が受入基準と合っていること", "目視に漏れが無いこと", "AI の領域が人の領域と意味の上で食い違っていないこと"];
    assert_eq!(report.non_claims, want);
}

fn decision(id: &str, relates_to: &str) -> (String, String) {
    let text = format!("---\nformat: sdh/decision@1\nid: {id}\ntitle: t\nrelates_to: {relates_to}\nrejected: [{{ option: x, reason: y }}]\n---\n");
    (format!("spec/decisions/{id}.md"), text)
}

/// コンテキスト from のコードが、to のコードに依存する観測事実。
fn dependency(from: &str, to: &str) -> Fact {
    let value = [("target", to), ("from_context", from), ("to_context", to)].map(|(k, v)| (k, JsonValue::str(v)));
    let evidence = Evidence { origin: Origin::Telescope, source: SourceLocation::at("src/a.go", 3), digest: None, observer: "x".into() };
    Fact::new(FactKind::Relation, "code", from, "imports", JsonValue::object(value), evidence)
}

/// 指摘ごとの、添えた設計判断の ID。
fn linked(p: &SpecProject, facts: &[Fact], findings: &mut [Finding]) -> Vec<Vec<String>> {
    link_decisions(&p.spec(), facts, findings);
    let ids = findings.iter().map(|f| f.decisions.iter().map(|d| d.id.clone()).collect()).collect();
    println!("実際: 設計判断={ids:?}");
    ids
}

#[test]
fn ac_0005_37_decision_about_a_law_and_a_context() {
    let (path, text) = decision("ADR-0001", "[CONTEXT-BOUNDARY, ordering]");
    let facts = [dependency("ordering", "settlement"), dependency("payment", "settlement")];
    let on = |law: &str, fact: &Fact| Finding { facts: vec![fact.id().clone()], ..error(law, "m", "src/a.go:3") };
    let mut findings = [on("CONTEXT-BOUNDARY", &facts[0]), on("CONTEXT-BOUNDARY", &facts[1]), on("LAYER-DIRECTION", &facts[0])];
    let ids = linked(&SpecProject::new().with(&path, &text), &facts, &mut findings);
    assert_eq!(ids, [vec!["ADR-0001".to_string()], vec![], vec![]]);
    let decision = &findings[0].decisions[0];
    assert_eq!(decision.at, "spec/decisions/ADR-0001.md:3");
    assert_eq!(decision.rejected, [("x".to_string(), "y".to_string())]);
}

#[test]
fn ac_0005_38_decision_about_only_one_side() {
    let mut p = SpecProject::new().with(MODEL, "format: sdh/model@1\ncontext: main\naggregates:\n  - { name: Coupon, root: Coupon }\n");
    for (id, relates_to) in [("ADR-0001", "[LAYER-DIRECTION]"), ("ADR-0002", "[Coupon]"), ("ADR-0003", "[]")] {
        let (path, text) = decision(id, relates_to);
        p = p.with(&path, &text);
    }
    let mut findings = [error("LAYER-DIRECTION", "m", "src/a.go:3"), error("MODEL-CODE-NAME", "m", &format!("{MODEL}:4"))];
    assert_eq!(linked(&p, &[], &mut findings), [["ADR-0001"], ["ADR-0002"]]);
}

/// 適合テストのすべての案件で、JSON の全体が expected.json と 1 文字も違わないか。
#[test]
fn json_of_the_conformance_cases() {
    let cases = std::fs::read_dir(repo_root().join("conformance/testdata/cases")).unwrap();
    let mut compared = 0;
    for case in cases.map(|entry| entry.unwrap().file_name().into_string().unwrap()) {
        let mut input = input_on_disk(Workspace::from_case(&case).path());
        if case == "16-acceptance-expiry" {
            // 受容の記録を読むのは confirmation。ここでは、記録と同じ内容を値で渡す
            let entry = |line, id: &str, until| {
                let message = format!("REQ-0001-{id}：どの集約・方針・流れに触れるかが書かれていません（touches が無いか、コンテキストだけ）");
                waiver("SPEC-BLUR", &format!("{FEATURE}:{line}"), &message, until)
            };
            input.waivers = Ok(vec![entry(10, "03", ""), entry(6, "01", "2026-06-30"), entry(8, "02", "2026-07-01")]);
            input.today = Some("2026-07-01".into());
        }
        let json = report_json::json(&judged(&input));
        println!("実際: {case} の JSON={json}");
        let expected = repo_file(&format!("conformance/testdata/cases/{case}/expected.json"));
        assert_eq!(json, since_baseline::json(&case, &expected), "{case}");
        compared += 1;
    }
    assert_eq!(compared, 25);
}

/// 受容の記録を読めなければ、どの警告も受容済みにせず、理由を未観測に出す。記録を読んで理由を作るのは confirmation。
#[test]
fn waivers_that_cannot_be_read() {
    let report = judged(&JudgeInput { waivers: Err("理由".into()), ..input_of(&blurred()) });
    assert!(report.findings.iter().all(|f| f.waiver.is_none()));
    assert_eq!(report.unobserved.iter().filter(|u| **u == Unobserved::new("spec/acceptances.yaml", "理由")).count(), 1);
}
