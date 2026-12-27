//! 例の案件。規則に当たらないものと、すべての規則に当たるもの。

use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::carry_over::{FoundReceipt, NoReceipt};
use sdh::attestation::domain::coverage::Coverage;
use sdh::attestation::domain::current_receipt::CurrentReceipt;
use sdh::attestation::domain::lint::{Lint, LintFinding};
use sdh::attestation::domain::outcome::{AcceptanceResult, TestOutcome};
use sdh::attestation::domain::receipt::Receipt;
use sdh::specification::domain::bundle::BundleName;
use sdh::verdict::domain::confirmed::{LeftFinding, LeftFindingAnswer, SignoffKind, SignoffState, SignoffStatus};
use sdh::verdict::domain::decision_point::DecisionPoint;
use sdh::verdict::domain::input::JudgeInput;

use super::super::support::code_project::{FIELD_FILE, MAP_FILE, code_project, go};
use super::super::support::judging::{input_of, input_on_disk};
use super::super::support::spec_project::{SpecProject, real_ids};
use super::{FEATURE, MODEL, keys, keys_of, points, points_of};

/// どの検査範囲の規則にも当たらない field.yaml。
pub const CLEAN_FIELD: &str = "format: sdh/field@1
contexts: [main]
laws: [builtin/*]
external_contracts: []
environment_contracts: []
out_of_field: []
code:
  include: [src/**]
  readers: []
  contexts:
    - { match: \"src/main/domain/**\", context: main, layer: domain }
";
/// CLEAN_FIELD の、割り当ての行。
pub const PLACE: &str = "    - { match: \"src/main/domain/**\", context: main, layer: domain }\n";

pub fn clean_field() -> SpecProject {
    SpecProject::new().with(FIELD_FILE, CLEAN_FIELD)
}

pub fn field_keys(from: &str, to: &str) -> Vec<String> {
    keys(&points(&clean_field().replacing(FIELD_FILE, from, to), "field"))
}

/// 検査範囲の、F9 以外のすべての規則に当たる案件。
pub fn every_field_rule() -> SpecProject {
    let field = "format: sdh/field@1
contexts: [a, b]
laws: [project/*]
out_of_field:
  - { item: 決済, reason: r }
  - { item: LONG, reason: r }
code:
  include: [src/**, tools/**]
  readers:
    - { lang: cobol, by: visual, extensions: [.cob] }
  contexts:
    - { match: \"src/a/domain/**\", context: a, layer: domain }
    - { match: \"src/a/infra/**\", context: a, layer: infra }
    - { match: \"src/old/**\", context: a, layer: domain } # 移す前の場所
";
    SpecProject::new()
        .with(FIELD_FILE, &field.replace("LONG", &"x".repeat(201)))
        .with(MAP_FILE, "format: sdh/context-map@1\ncontexts:\n  - { name: a, title: 注文 }\n  - { name: b }\n")
}

/// S7（いつも出る）のほかの、どの戦略設計の規則にも当たらない context-map.yaml。
pub const CLEAN_MAP: &str = "format: sdh/context-map@1
name: n
purpose: p
background: b
public_contracts: []
contexts:
  - { name: a, title: 注文 }
  - { name: b }
relations:
  - { id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier, carries: [Money] }
";
pub const BOUNDARIES: &str = "S7:sheet-summary";

pub fn clean_map() -> SpecProject {
    SpecProject::new().with(MAP_FILE, CLEAN_MAP)
}

pub fn strategy_keys(project: &SpecProject) -> Vec<String> {
    keys(&points(project, "strategy"))
}

/// 関係 REL-0001 に、変換 TR-0001 を足す。
pub fn translated(from: &str, to: &str) -> SpecProject {
    let translation = format!("carries: [Money], translations: [{{ id: TR-0001, value: Money, source: s, from: {from}, to: {to}, rationale: r }}] }}");
    clean_map().replacing(MAP_FILE, "carries: [Money] }", &translation)
}

/// 流れを足す。promises は（ID・理由）。
pub fn flow(project: SpecProject, id: &str, contexts: &[&str], promises: &[(&str, &str)]) -> SpecProject {
    let steps: Vec<String> = contexts.iter().map(|context| format!("{{ context: {context} }}")).collect();
    let promise = |(id, reason): &(&str, &str)| format!("{{ id: {id}, statement: 一致する, tolerance: 0, rationale: {reason:?} }}");
    let promises: Vec<String> = promises.iter().map(promise).collect();
    let text = format!(
        "format: sdh/flow@1\nid: {id}\ntitle: 流れ\ncarries: Money\nsteps: [{}]\nend_to_end: [{}]\n",
        steps.join(", "),
        promises.join(", ")
    );
    project.with(&format!("spec/flows/{id}.yaml"), &text)
}

pub const GLOSSARY: &str = "spec/strategic/glossary.yaml";
pub const TERMS: &str = "format: sdh/glossary@1
terms:
  - { term: 注文, meanings: [{ context: a, definition: d }, { context: b, definition: e }] }
  - { term: 顧客, meanings: [{ context: a, definition: d }, { context: b, definition: e }] }
";

/// 戦略設計の、S1 以外のすべての規則に当たる案件。
pub fn every_strategy_rule() -> SpecProject {
    let project = translated("{ rounding: floor }", "{ rounding: half_up }")
        .replacing(MAP_FILE, "name: n\npurpose: p\nbackground: b\npublic_contracts: []\n", "")
        .replacing(MAP_FILE, "  - { name: b }\n", "  - { name: b }\n  - { name: c, title: 精算 }\n")
        .with(GLOSSARY, TERMS);
    let project = flow(project, "FLOW-0001", &["a", "b"], &[("E2E-0001", "監査の求め"), ("E2E-0002", "別の理由")]);
    let project = flow(project, "FLOW-0002", &["a", "b"], &[("E2E-0003", "監査の求め"), ("E2E-0004", "監査の求め")]);
    flow(project, "FLOW-0003", &["a"], &[])
}

/// 集約 Order に、（ID・理由）の不変条件を持つ案件。
pub fn invariants(reasons: &[(&str, &str)]) -> SpecProject {
    let invariant = |(id, reason): &(&str, &str)| format!("{{ id: {id}, statement: 合計は正しい, rationale: {reason:?} }}");
    let list: Vec<String> = reasons.iter().map(invariant).collect();
    let aggregate = format!("{{ name: Order, root: Order, invariants: [{}] }}", list.join(", "));
    SpecProject::new().with(MODEL, &format!("format: sdh/model@1\ncontext: main\naggregates:\n  - {aggregate}\n"))
}

/// INV-0001 からの連番の不変条件に、理由を 1 つずつ書いた案件。
pub fn reasons(reasons: &[&str]) -> SpecProject {
    let ids: Vec<String> = (1..=reasons.len()).map(|i| format!("INV-{i:04}")).collect();
    invariants(&ids.iter().map(String::as_str).zip(reasons.iter().copied()).collect::<Vec<_>>())
}

pub const POLESTARS: &str = "spec/polestars.yaml";

pub fn with_polestars(project: SpecProject) -> SpecProject {
    project.with(POLESTARS, "format: sdh/polestars@1\npolestars:\n  - { pattern: 集約, path: src/order.go }\n")
}

/// 戦術設計の記録の後に、changed のファイルが変わった入力。
pub fn with_model_record(project: &SpecProject, changed: &[&str]) -> JudgeInput {
    let state = SignoffState {
        bundle: BundleName::parse("model").unwrap(),
        kind: SignoffKind::Approval,
        status: if changed.is_empty() { SignoffStatus::Valid } else { SignoffStatus::Stale },
        reason: String::new(),
        record: Some("spec/approvals/model.yaml".into()),
        changed: changed.iter().map(|file| file.to_string()).collect(),
    };
    JudgeInput { signoffs: vec![state], ..input_of(project) }
}

/// 戦術設計のすべての規則に当たる入力。
pub fn every_model_rule() -> JudgeInput {
    let project = reasons(&["", "旧版と同じ", "旧版と同じ。上限は 5 件に決めた", "旧版と同じ", "監査の求め"]);
    with_model_record(&with_polestars(project), &[POLESTARS])
}

/// 機能仕様 1 つ。requirements は 1 行の書き方の中身、acceptance は（受入基準の ID・要求の ID）。
pub fn feature(id: &str, head: &str, requirements: &[String], acceptance: &[(&str, &str)]) -> String {
    let requirements: String = requirements.iter().map(|r| format!("  - {{ {r} }}\n")).collect();
    let line = |(id, requirement): &(&str, &str)| format!("  - {{ id: {id}, requirement: {requirement}, given: g, when: w, then: t }}\n");
    let acceptance: String = acceptance.iter().map(line).collect();
    let acceptance = if acceptance.is_empty() { acceptance } else { format!("acceptance:\n{acceptance}") };
    format!("format: sdh/feature@1\nid: {id}\ntitle: 機能\n{head}requirements:\n{requirements}{acceptance}")
}

/// 要求の 1 行の書き方。main に触れる。
pub fn requirement(id: &str, ears: &str, reason: &str) -> String {
    format!("id: {id}, ears: {ears:?}, rationale: {reason:?}, touches: {{ context: main }}")
}

/// 要求だけを持つ機能仕様 FEAT-0001 の案件。
pub fn requirements(list: &[String]) -> SpecProject {
    SpecProject::new().with(FEATURE, &feature("FEAT-0001", "purpose: p\n", list, &[]))
}

/// 文だけが違う要求 REQ-0001-01、REQ-0001-02、… を持つ案件。
pub fn saying(ears: &[&str]) -> SpecProject {
    let list: Vec<String> = (1..).zip(ears).map(|(i, ears)| requirement(&format!("REQ-0001-0{i}"), ears, "r")).collect();
    requirements(&list)
}

pub fn feature_rule(project: &SpecProject, rule: &str) -> Vec<String> {
    keys_of(&points(project, "feature"), rule)
}

/// 使っている外部の公開契約「決済」のある案件にする。
pub fn using_payment() -> SpecProject {
    clean_field().replacing(FIELD_FILE, "external_contracts: []", "external_contracts: [{ name: 決済, kind: api, provider: p, contexts: [main] }]")
}

/// 機能仕様のすべての規則に当たる案件。
pub fn every_feature_rule() -> SpecProject {
    let list = [
        "id: REQ-0001-01, ears: 記録する".to_string(),
        requirement("REQ-0001-02", "NOPASSWD を書く", "旧版と同じ"),
        requirement("REQ-0001-03", "一覧を出す", "旧版と同じ。ADR-0002 に従う"),
        requirement("REQ-0001-04", "記録する", "旧版と同じ"),
        requirement("REQ-0001-05", "パスワードを聞く", "監査の求め"),
    ];
    let acceptance =
        [("AC@0001-02", "REQ-0001-02"), ("AC@0001-03", "REQ-0001-03"), ("AC@0001-04", "REQ-0001-04"), ("AC@0001-05", "REQ-0001-05")];
    flow(using_payment().with(FEATURE, &feature("FEAT-0001", "", &list, &acceptance)), "FLOW-0001", &["main"], &[])
}

pub fn first_acceptance() -> AcceptanceId {
    acceptance_id(1)
}

/// 例の案件の、番号が n の受入基準。
pub fn acceptance_id(n: usize) -> AcceptanceId {
    AcceptanceId::new(&real_ids(&format!("AC@0001-0{n}")))
}

/// 受入基準が count 個ある案件の入力に、受領証を入れる。
pub fn with_receipt(count: usize, receipt: Receipt) -> JudgeInput {
    let ids: Vec<String> = (1..=count).map(|n| acceptance_id(n).to_string()).collect();
    let acceptance: Vec<(&str, &str)> = ids.iter().map(|id| (id.as_str(), "REQ-0001-01")).collect();
    let project = SpecProject::new().with(FEATURE, &feature("FEAT-0001", "", &[requirement("REQ-0001-01", "src/old-api を読む", "r")], &acceptance));
    let found = FoundReceipt { receipt, commit: "abc1234".into() };
    JudgeInput { receipt: Some(CurrentReceipt::new(Ok(found), vec![])), ..input_of(&project) }
}

/// 1 つ目の受入基準のテスト checks が合格し、確認した値も、カバレッジも、指摘の無い静的解析もある受領証。
pub fn good_receipt() -> Receipt {
    Receipt {
        command: vec!["cargo".into(), "test".into()],
        results: [(first_acceptance(), AcceptanceResult::Pass)].into(),
        tests: [("checks".to_string(), TestOutcome::Pass)].into(),
        evidence: [("checks".to_string(), "実際: 1".to_string())].into(),
        links: [(first_acceptance(), vec!["checks".to_string()])].into(),
        coverage: Some(Coverage::default()),
        lint: Some(Lint::default()),
        ..Receipt::default()
    }
}

pub fn verify_keys(receipt: Receipt) -> Vec<String> {
    keys(&points_of(&with_receipt(1, receipt), "verify"))
}

pub fn lint_with(level: &str, count: u64) -> Lint {
    let finding = |line| LintFinding { tool: "vet".into(), rule: "r".into(), level: level.into(), file: "a.go".into(), line, message: "m".into() };
    Lint { tools: vec!["vet".into()], findings: (1..=count).map(finding).collect() }
}

pub fn left(answer: LeftFindingAnswer) -> LeftFinding {
    let bundle = BundleName::parse("verify").unwrap();
    LeftFinding { bundle, reviewer: "code-reviewer".into(), summary: "src/old-api が違う".into(), at: String::new(), answer, reason: "意図".into() }
}

pub fn reading_a_file() -> Vec<String> {
    ["bash", "-c", "cat result.json"].map(String::from).to_vec()
}

/// 実装と検証の、V1 と、V8 か V9 の一方を除くすべての規則に当たる入力。
pub fn every_verify_rule(lint: Option<Lint>) -> JudgeInput {
    let receipt = Receipt { dirty: true, command: reading_a_file(), evidence: Default::default(), coverage: None, lint, ..good_receipt() };
    let mut input = with_receipt(2, receipt);
    input.receipt.as_mut().unwrap().uncommitted = vec!["src/a.rs".into()];
    input.left_findings = vec![left(LeftFindingAnswer::Declined)];
    input
}

pub fn missing_receipt() -> JudgeInput {
    JudgeInput { receipt: Some(CurrentReceipt::new(Err(NoReceipt::NotFound), vec![])), ..with_receipt(1, Receipt::default()) }
}

pub const CAUSE: &str = "cause: learning\n";

/// 集約 Order の不変条件 INV-0001・法則 LAW-0001・通しの約束 E2E-0001 と、変更要求 CHG-0001 のある案件。
/// Order のコードもあるので、影響範囲をすべてたどれる。
pub fn change(kind: &str, affects: &str, cause: &str) -> SpecProject {
    let model = "format: sdh/model@1\ncontext: main\naggregates:\n  - { name: Order, root: Order, invariants: [{ id: INV-0001, statement: s, rationale: r }] }\n";
    let project = code_project("[builtin/*]", &["go"], &["name: main"], &[])
        .with(MODEL, model)
        .with("src/main/domain/order.go", &go("domain", &[], "type Order struct{}\n"))
        .with("spec/laws.yaml", "format: sdh/laws@1\nlaws:\n  - { id: LAW-0001, statement: s, rationale: r }\n");
    flow(project, "FLOW-0001", &["main"], &[("E2E-0001", "r")]).with(
        "spec/changes/CHG-0001.yaml",
        &format!("format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [OBS-0001]\nkind: {kind}\n{cause}affects: {affects}\nrationale: 使われていない\n"),
    )
}

pub fn change_points(project: &SpecProject) -> Vec<DecisionPoint> {
    points_of(&input_on_disk(project.on_disk().path()), "change:CHG-0001")
}

pub fn change_keys(kind: &str, affects: &str, cause: &str) -> Vec<String> {
    keys(&change_points(&change(kind, affects, cause)))
}

pub fn with_out_of_field(project: SpecProject) -> SpecProject {
    project.replacing(FIELD_FILE, "contexts: [main]\n", "contexts: [main]\nout_of_field: [{ item: 外部の決済, reason: r }]\n")
}

/// 変更要求のすべての規則に当たる案件。
pub fn every_change_rule() -> SpecProject {
    with_out_of_field(change("shrink", "[E2E-0001, INV-0001]", ""))
}

/// CLEAN_MAP から、関係を除いた案件。
pub fn unrelated() -> SpecProject {
    SpecProject::new().with(MAP_FILE, CLEAN_MAP.split("relations:").next().unwrap())
}
