//! コードを見る法則：層の向き・コンテキストの境目・名前・運ぶ値・受入基準とテストの結び付き・目視。

use sdh::specification::domain::bundle::Stage;
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::domain::report::Report;

use super::super::support::code_project::{FIELD_FILE, MAP_FILE, code_project, go, go_tests, judged_on_disk, visual_line};
use super::super::support::judging::{input_on_disk, judged, messages, of_law, unobserved_of};
use super::super::support::spec_project::{SpecProject, real_ids};
use super::{at, examined};

const GLOSSARY: &str = "spec/strategic/glossary.yaml";

/// コンテキスト context の model.yaml に、集約を 1 行に 1 つ置く。最初の集約は 4 行目。
fn with_aggregates(p: SpecProject, context: &str, names: &[&str]) -> SpecProject {
    let aggregates: String = names.iter().map(|name| format!("  - {{ name: {name}, root: {name} }}\n")).collect();
    p.with(&format!("spec/contexts/{context}/model.yaml"), &format!("format: sdh/model@1\ncontext: {context}\naggregates:\n{aggregates}"))
}

fn places<'a>(report: &'a Report, law: &str) -> Vec<&'a str> {
    of_law(report, law).into_iter().map(|f| f.trace[0].as_str()).collect()
}

fn reasons<'a>(report: &'a Report, law: &str) -> Vec<&'a str> {
    unobserved_of(report, law).into_iter().map(|u| u.reason.as_str()).collect()
}

const SHOPS: [&str; 2] = ["name: ordering", "name: payment"];
const PAYMENT_USES_ORDERING: &str = "id: REL-0001, upstream: ordering, downstream: payment";

#[test]
fn ac_0006_14_domain_depends_on_outside() {
    let imports = ["database/sql", "src/other", "fmt", "src/ordering/infrastructure"];
    let p = code_project("[LAYER-DIRECTION]", &["go"], &["name: ordering"], &[])
        .with("src/ordering/domain/order.go", &go("domain", &imports, ""))
        .with("src/ordering/infrastructure/repo.go", &go("infrastructure", &["src/ordering/domain"], ""))
        .with("src/other/x.go", &go("other", &[], ""));
    let report = judged_on_disk(&p);
    let want = "ドメイン層の src/ordering/domain が、infrastructure 層の src/ordering/infrastructure に依存しています";
    assert_eq!(messages(&report, "LAYER-DIRECTION"), [want]);
    assert_eq!(places(&report, "LAYER-DIRECTION"), ["src/ordering/domain/order.go:6"]);
    assert_eq!(report.findings[0].severity.name(), "error");
}

const ORDER_CS: &str = "class Order {}\n";

/// AI の目視だけでコードを見る案件。目視のファイルは V。
fn seen(laws: &str, lines: &str) -> SpecProject {
    code_project(laws, &["go"], &["name: a", "name: b"], &[])
        .replacing(FIELD_FILE, "lang: go, by: telescope", "lang: csharp, by: visual, extensions: [.cs]")
        .with("src/a/domain/x.cs", ORDER_CS)
        .with("src/a/infrastructure/y.cs", ORDER_CS)
        .with("src/b/domain/z.cs", ORDER_CS)
        .with(V, lines)
}

const V: &str = ".sdh/visual/v.ndjson";

/// src/a/domain/x.cs から target への依存の目視。content は、目視したときのファイルの内容。
fn seen_dependency(target: &str, content: &str) -> String {
    visual_line("src/a/domain/x.cs", "depends_on", &format!("{{\"target\":\"{target}\"}}"), "src/a/domain/x.cs:1", content)
}

#[test]
fn ac_0006_15_visual_dependency() {
    let report = judged_on_disk(&seen("[LAYER-DIRECTION]", &seen_dependency("src/a/infrastructure/y.cs", ORDER_CS)));
    let found = of_law(&report, "LAYER-DIRECTION");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].severity.name(), found[0].strength.name()), ("error", "visual"));
}

#[test]
fn ac_0006_16_direction_of_a_relation() {
    let p = code_project("[CONTEXT-BOUNDARY]", &["go"], &SHOPS, &[PAYMENT_USES_ORDERING])
        .with("src/payment/domain/p.go", &go("domain", &["src/ordering/domain"], ""))
        .with("src/ordering/domain/o.go", &go("domain", &[], ""))
        .with("src/ordering/application/s.go", &go("application", &["src/ordering/domain", "src/payment/domain"], ""));
    let report = judged_on_disk(&p);
    let found = messages(&report, "CONTEXT-BOUNDARY");
    assert_eq!(found.len(), 1);
    assert!(found[0].ends_with("ordering から payment への関係が宣言されていません"));
    assert_eq!(places(&report, "CONTEXT-BOUNDARY"), ["src/ordering/application/s.go:4"]);
}

#[test]
fn ac_0006_17_code_outside_of_contexts() {
    let p = code_project("[CONTEXT-BOUNDARY]", &["go"], &["name: ordering"], &[])
        .with("src/ordering/domain/o.go", &go("domain", &[], ""))
        .with("src/tools/run.go", &go("tools", &["src/ordering/domain"], ""));
    assert_eq!(of_law(&judged_on_disk(&p), "CONTEXT-BOUNDARY").len(), 0);
}

#[test]
fn ac_0006_18_aggregate_without_a_type() {
    let p = with_aggregates(code_project("[MODEL-CODE-NAME]", &["go"], &SHOPS, &[]), "ordering", &["Order", "Coupon"])
        .with("src/ordering/domain/o.go", &go("domain", &[], "type Order struct{}\n"))
        .with("src/payment/domain/p.go", &go("domain", &[], "type Coupon struct{}\n"));
    let report = judged_on_disk(&p);
    assert_eq!(messages(&report, "MODEL-CODE-NAME"), ["集約 Coupon に当たる型（またはプログラム）が、ordering のコードにありません"]);
    assert_eq!(places(&report, "MODEL-CODE-NAME"), [at("spec/contexts/ordering/model.yaml", 5)]);
    assert_eq!(report.findings[0].severity.name(), "error");
}

#[test]
fn ac_0006_19_before_types_are_written() {
    let p = with_aggregates(code_project("[MODEL-CODE-NAME]", &["go"], &SHOPS, &[]), "ordering", &["Order"]);
    let p = with_aggregates(p, "payment", &["Payment"]).with("src/ordering/domain/o.go", &go("domain", &[], ""));
    let report = judged_on_disk(&p);
    assert_eq!(of_law(&report, "MODEL-CODE-NAME").len(), 0);
    let found: Vec<(&str, &str)> = unobserved_of(&report, "MODEL-CODE-NAME").iter().map(|u| (u.what.split(' ').next().unwrap(), u.reason.as_str())).collect();
    let want = [
        ("ordering", "ordering のコードに、型の宣言がまだ無い（型を書く前）"),
        ("payment", "payment のコードを解析できていない（検査範囲に無い、または読み方が未実装）"),
    ];
    assert_eq!(found, want);
}

const COBOL: &str = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. INV001.\n       PROCEDURE DIVISION.\n           GOBACK.\n";

#[test]
fn ac_0006_20_names_of_programs() {
    let result = |names: &str| {
        let p = with_aggregates(code_project("[MODEL-CODE-NAME]", &["netcobol"], &["name: billing"], &[]), "billing", &["Invoice"]);
        let field = String::from_utf8(p.files().0[FIELD_FILE].clone()).unwrap();
        let report = judged_on_disk(&p.with(FIELD_FILE, &(field + names)).with("src/billing/domain/INV001.cbl", COBOL));
        (of_law(&report, "MODEL-CODE-NAME").len(), reasons(&report, "MODEL-CODE-NAME").iter().map(|r| r.to_string()).collect::<Vec<_>>())
    };
    let rule = |program: &str| format!("  names: [{{ lang: netcobol, aggregate: Invoice, program: \"{program}\" }}]\n");
    assert_eq!(result(""), (0, vec!["型の無い言語（NetCOBOL）の命名のルールが field.yaml の code.names に無い".to_string()]));
    assert_eq!(result(&rule("inv*")), (0, vec![]));
    assert_eq!(result(&rule("ZZZ*")), (1, vec![]));
}

/// payment の Go のコードが、ordering の Order（domain）と Service（application）を使う案件。
fn using_types(laws: &str, relations: &[&str]) -> SpecProject {
    code_project(laws, &["go"], &SHOPS, relations)
        .with("src/ordering/domain/o.go", &go("domain", &[], "type Order struct{}\n"))
        .with("src/ordering/application/s.go", &go("application", &[], "type Service struct{}\n"))
        .with(
            "src/payment/application/p.go",
            &go("application", &["src/ordering/domain"], "import app \"m/src/ordering/application\"\n\nvar o domain.Order\nvar s app.Service\n"),
        )
}

#[test]
fn ac_0006_21_type_that_is_not_carried() {
    for (carries, want) in [("[Money]", 1), ("[Money, Order]", 0)] {
        let input = input_on_disk(using_types("[CARRIES-TYPE]", &[&format!("{PAYMENT_USES_ORDERING}, carries: {carries}")]).on_disk().path());
        let used: Vec<&str> = input.observed.facts.iter().filter(|f| f.predicate() == "uses_type").map(|f| f.text("type")).collect();
        assert!(used.contains(&"Order") && used.contains(&"Service"), "{used:?}");
        let report = judged(&input);
        let found = messages(&report, "CARRIES-TYPE");
        assert_eq!(found.len(), want, "{carries}");
        assert!(found.iter().all(|m| m.ends_with("payment から ordering への関係の運ぶ値（carries）に Order がありません")));
    }
}

#[test]
fn ac_0006_22_types_without_a_relation() {
    let report = judged_on_disk(&using_types("[CARRIES-TYPE, CONTEXT-BOUNDARY]", &[]));
    assert_eq!(of_law(&report, "CARRIES-TYPE").len(), 0);
    let found = of_law(&report, "CONTEXT-BOUNDARY");
    assert!(!found.is_empty() && found.iter().all(|f| f.severity.name() == "error"));
}

#[test]
fn ac_0006_23_languages_without_type_references() {
    let report = |relations: &[&str]| {
        let p = code_project("[CARRIES-TYPE]", &["rust", "java"], &SHOPS, relations)
            .with("Cargo.toml", "[package]\nname = \"m\"\nversion = \"0.1.0\"\n")
            .with("src/ordering/domain/o.rs", "pub struct Order;\n")
            .with("src/payment/domain/P.java", "package payment.domain;\nclass P {}\n");
        judged_on_disk(&p)
    };
    let related = report(&[PAYMENT_USES_ORDERING]);
    let found: Vec<(&str, &str)> = unobserved_of(&related, "CARRIES-TYPE").iter().map(|u| (u.what.as_str(), u.reason.as_str())).collect();
    assert_eq!(found, [("java・rust のコードの型の参照（CARRIES-TYPE）", "型の参照を読めるのは Go のコード解析だけ")]);
    assert_eq!(unobserved_of(&report(&[]), "CARRIES-TYPE").len(), 0);
}

fn with_terms(p: SpecProject, terms: &str) -> SpecProject {
    p.with(GLOSSARY, &format!("format: sdh/glossary@1\nterms:\n{terms}"))
}

#[test]
fn ac_0006_24_term_without_a_type() {
    let report = |types: &str| {
        let term = "  - term: 決済の依頼\n    code_name: PaymentRequest\n    meanings: [{ context: payment, definition: d }]\n";
        let p = with_terms(code_project("[GLOSSARY-CODE-NAME]", &["go"], &["name: payment"], &[]), term);
        judged_on_disk(&p.with("src/payment/domain/p.go", &go("domain", &[], types)))
    };
    let missing = report("type Payment struct{}\n");
    let want = "言葉 決済の依頼 の code_name PaymentRequest に当たる型（またはプログラム）が、payment のコードにありません";
    assert_eq!(messages(&missing, "GLOSSARY-CODE-NAME"), [want]);
    assert_eq!(places(&missing, "GLOSSARY-CODE-NAME"), [at(GLOSSARY, 4)]);
    assert_eq!(missing.findings[0].severity.name(), "error");
    assert_eq!(of_law(&report("type Payment struct{}\ntype PaymentRequest struct{}\n"), "GLOSSARY-CODE-NAME").len(), 0);
}

/// 型 InA が a に、型 InB が b にある案件。
fn two_contexts(laws: &str) -> SpecProject {
    code_project(laws, &["go"], &["name: a", "name: b"], &[])
        .with("src/a/domain/a.go", &go("domain", &[], "type InA struct{}\n"))
        .with("src/b/domain/b.go", &go("domain", &[], "type InB struct{}\n"))
}

#[test]
fn ac_0006_25_terms_that_are_not_reported() {
    let terms = "  - { term: 集約, code_name: Order, meanings: [{ context: a, definition: d }] }\n  - { term: 名前なし, meanings: [{ context: a, definition: d }] }\n  - { term: 両方, code_name: InB, meanings: [{ context: a, definition: d }, { context: b, definition: d }] }\n  - { term: 意味なし, code_name: InB }\n";
    let report = judged_on_disk(&with_terms(with_aggregates(two_contexts("[GLOSSARY-CODE-NAME]"), "a", &["Order"]), terms));
    assert_eq!(of_law(&report, "GLOSSARY-CODE-NAME").len(), 0);
}

#[test]
fn ac_0006_26_term_before_types_are_written() {
    let term = "  - { term: 依頼, code_name: Request, meanings: [{ context: a, definition: d }] }\n";
    let p = code_project("[GLOSSARY-CODE-NAME]", &["go"], &["name: a"], &[]).with("src/a/domain/a.go", &go("domain", &[], ""));
    let report = judged_on_disk(&with_terms(p, term));
    assert_eq!(of_law(&report, "GLOSSARY-CODE-NAME").len(), 0);
    let found = unobserved_of(&report, "GLOSSARY-CODE-NAME");
    assert_eq!(found.len(), 1);
    assert!(found[0].what.contains("依頼") && found[0].what.contains("Request"));
    assert_eq!(found[0].reason, "その言葉を使うコンテキストのコードに、型の宣言が無い（検査範囲に無い、または書く前）");
}

#[test]
fn ac_0006_62_term_without_meanings() {
    let report = judged_on_disk(&with_terms(two_contexts("[GLOSSARY-CODE-NAME]"), "  - { term: 語, code_name: Nope }\n"));
    let want = "言葉 語 の code_name Nope に当たる型（またはプログラム）が、a・b のコードにありません";
    assert_eq!(messages(&report, "GLOSSARY-CODE-NAME"), [want]);
    assert_eq!(report.findings[0].severity.name(), "error");
}

/// Go のテストが numbers の番号を持つ案件。
fn tested(numbers: &[&str]) -> SpecProject {
    code_project("[AC-TEST]", &["go"], &["name: a"], &[]).with("src/a/domain/a_test.go", &go_tests("domain", numbers))
}

/// 機能仕様の承認が有効な案件として判定する。
fn judged_approved(p: &SpecProject) -> Report {
    judged(&JudgeInput { signoffs: vec![examined(Stage::Feature, "", &[])], ..input_on_disk(p.on_disk().path()) })
}

#[test]
fn ac_0006_27_weight_of_an_untested_criterion() {
    let p = |head: &str| tested(&["0002_01_X"]).feature("FEAT-0001", head).feature("FEAT-0002", "");
    let result = |report: Report| of_law(&report, "AC-TEST").iter().map(|f| (f.severity.name(), f.message.clone())).collect::<Vec<_>>();
    let message = |state: &str| real_ids(&format!("受入基準 AC@0001-01 を確認するテストがありません（FEAT-0001 は{state}）"));
    assert_eq!(result(judged_on_disk(&p("status: live\n"))), [("error", message("本番で動いている"))]);
    assert_eq!(result(judged_approved(&p(""))), [("warning", message("承認済み"))]);
    assert_eq!(result(judged_on_disk(&p(""))), []);
}

#[test]
fn ac_0006_28_keyword_of_an_id() {
    let p = tested(&["0001_01_One"]).feature("FEAT-0001", "status: live\n").replacing(super::FEATURE, "id: AC@0001-01", "id: AC@0001-01-ONE");
    assert_eq!(of_law(&judged_on_disk(&p), "AC-TEST").len(), 0);
}

#[test]
fn ac_0006_29_test_of_an_unknown_criterion() {
    let report = judged_on_disk(&tested(&["0001_01_X", "0009_01_X", "0009_01_Y"]).feature("FEAT-0001", ""));
    let found = of_law(&report, "AC-TEST");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity.name(), "warning");
    assert!(found[0].message.ends_with(&real_ids("が、仕様に無い受入基準 AC@0009-01 を指しています")));
    let line = if found[0].message.contains("0009_01_X") { 4 } else { 5 };
    assert_eq!(found[0].trace, [at("src/a/domain/a_test.go", line)]);
}

#[test]
fn ac_0006_30_no_id_was_read() {
    let more = "then: t }\n  - { id: AC@0001-02, requirement: REQ-0001-01, given: g, when: w, then: t }\n  - { id: AC@0001-03, requirement: REQ-0001-01, given: g, when: w, then: t }\n";
    let p = code_project("[AC-TEST]", &["go"], &["name: a"], &[])
        .feature("FEAT-0001", "")
        .replacing(super::FEATURE, "then: t }\n", more)
        .with("src/a/domain/a.go", &go("domain", &[], ""))
        .with("test/a_test.go", &go_tests("test", &["0001_01_X"]));
    let report = judged_approved(&p);
    let found = of_law(&report, "AC-TEST");
    assert_eq!(found.iter().filter(|f| f.message.starts_with("受入基準 ")).count(), 3);
    assert_eq!(found.len(), 4);
    assert!(found.iter().all(|f| f.severity.name() == "warning"));
    let cause = found.iter().find(|f| f.message.starts_with("テストから受入基準の ID を 1 つも読めていません")).unwrap();
    assert_eq!((cause.trace.as_slice(), cause.degree), (&["spec/field.yaml".to_string()][..], 3.0));
}

#[test]
fn ac_0006_31_tests_that_cannot_be_read() {
    let p = || code_project("[AC-TEST]", &["netcobol"], &["name: billing"], &[]).with("src/billing/domain/INV001.cbl", COBOL);
    let report = judged_on_disk(&p().feature("FEAT-0001", "status: live\n"));
    assert_eq!(of_law(&report, "AC-TEST").len(), 0);
    let found: Vec<&str> = unobserved_of(&report, "AC-TEST").iter().map(|u| u.what.as_str()).collect();
    assert_eq!(found, ["受入基準とテストの結び付き（AC-TEST）"]);
    assert_eq!(unobserved_of(&judged_on_disk(&p()), "AC-TEST").len(), 0);
}

#[test]
fn ac_0006_40_invalid_visual() {
    let good = seen_dependency("src/a/domain/x.cs", ORDER_CS);
    let (no_digest, _) = good.split_once(",\"digest\"").unwrap();
    let missing = good.replace("\"source\":\"src/a/domain/x.cs:1\"", "\"source\":\"src/missing.cs:1\"");
    let report = judged_on_disk(&seen("[VISUAL-STALE]", &format!("{good}{good}{no_digest}}}}}}}\n{missing}")));
    let found = of_law(&report, "VISUAL-STALE");
    assert_eq!(places(&report, "VISUAL-STALE"), [at(V, 3), at(V, 4)]);
    for f in found {
        assert_eq!((f.gap.name(), f.severity.name()), ("visual", "error"));
        assert!(f.message.starts_with("目視の形か出典が違います："));
    }
}

#[test]
fn ac_0006_41_old_visual() {
    let lines = seen_dependency("src/a/infrastructure/y.cs", "old\n") + &seen_dependency("src/a/domain/x.cs", "old\n");
    let report = judged_on_disk(&seen("[VISUAL-STALE, LAYER-DIRECTION]", &lines));
    assert_eq!(report.findings.len(), 0);
    assert_eq!(report.unobserved.iter().filter(|u| u.what == "src/a/domain/x.cs の目視（2 件）").count(), 1);
}

/// 案件の法則。1 つが 1 行で、最初の法則は 3 行目。
fn forbidding(p: SpecProject, laws: &[(&str, &str)]) -> SpecProject {
    let law = |(i, (title, forbid)): (usize, &(&str, &str))| format!("  - {{ id: LAW-{:04}, title: \"{title}\", rationale: r, {forbid} }}\n", i + 1);
    p.with(LAWS_FILE, &format!("format: sdh/laws@1\nlaws:\n{}", laws.iter().enumerate().map(law).collect::<String>()))
}

const LAWS_FILE: &str = "spec/laws.yaml";
const A_USES_B: &str = "id: REL-0001, upstream: b, downstream: a";
const NO_B: &str = "forbid: { kind: relation, subject: { context: a }, predicate: depends_on, object: { context: b } }";

#[test]
fn ac_0006_53_findings_of_every_origin() {
    let p = |rest: &str| {
        let p = code_project("[project/*]", &["go"], &["name: a", "name: b"], &[A_USES_B]);
        forbidding(p, &[("a は b に依存しない", &format!("{NO_B}{rest}"))])
            .with("src/a/domain/a.go", &go("domain", &["src/b/domain"], ""))
            .with("src/b/domain/b.go", &go("domain", &[], ""))
    };
    let report = judged_on_disk(&p(""));
    let found = of_law(&report, "LAW-0001");
    assert_eq!(found.len(), 2);
    let one = |origin: &str| *found.iter().find(|f| f.message.ends_with(origin)).unwrap();
    assert_eq!(one("（仕様）").trace, [at(MAP_FILE, 6), at(LAWS_FILE, 3)]);
    assert_eq!(one("（コード）").trace, [at("src/a/domain/a.go", 3), at(LAWS_FILE, 3)]);
    for f in &found {
        assert_eq!(f.severity.name(), "error");
        assert_eq!(f.question, "「a は b に依存しない」に反してよい理由はありますか。あるなら、例外として ADR に残しますか");
    }
    let asked = judged_on_disk(&p(", question: なぜですか"));
    assert!(of_law(&asked, "LAW-0001").iter().all(|f| f.question == "なぜですか"));
    let visual = forbidding(seen("[project/*]", &seen_dependency("src/b/domain/z.cs", ORDER_CS)), &[("t", NO_B)]);
    let report = judged_on_disk(&visual);
    let found = of_law(&report, "LAW-0001");
    assert_eq!(found.len(), 1);
    assert!(found[0].message.ends_with("（目視）"));
    assert_eq!(found[0].strength.name(), "visual");
}

#[test]
fn ac_0006_54_roles_and_layers() {
    let shops = ["name: ordering, role: stellar-core", "name: payment, role: orbital"];
    let law = "forbid: { kind: relation, subject: { role: orbital }, predicate: depends_on, object: { role: stellar-core, layer: domain } }";
    let p = forbidding(code_project("[project/*]", &["go"], &shops, &[]), &[("t", law)])
        .with("src/payment/application/p.go", &go("application", &["src/ordering/domain", "src/ordering/application"], ""))
        .with("src/ordering/domain/o.go", &go("domain", &[], ""))
        .with("src/ordering/application/s.go", &go("application", &[], ""));
    let report = judged_on_disk(&p);
    assert_eq!(places(&report, "LAW-0001"), ["src/payment/application/p.go:3"]);
    assert_eq!(report.findings[0].severity.name(), "error");
}

#[test]
fn ac_0006_55_targets_outside_of_contexts() {
    let law = |target: &str| format!("forbid: {{ kind: relation, subject: {{ layer: application }}, predicate: imports_external, object: {{ target: {target} }} }}");
    let p = forbidding(code_project("[project/*]", &["go"], &["name: a"], &[]), &[("t", &law("os/exec")), ("t", &law("\"net/**\""))])
        .with("src/a/application/s.go", &go("application", &["os/exec", "net/http", "fmt"], ""))
        .with("src/a/infrastructure/r.go", &go("infrastructure", &["os/exec"], ""));
    let report = judged_on_disk(&p);
    let found: Vec<(&str, &str)> = report.findings.iter().map(|f| (f.law.as_str(), f.trace[0].as_str())).collect();
    assert_eq!(found, [("LAW-0001", "src/a/application/s.go:3"), ("LAW-0002", "src/a/application/s.go:4")]);
}

#[test]
fn ac_0006_67_runs_process() {
    let law = "forbid: { kind: relation, subject: { layer: application }, predicate: runs_process, object: { target: \"subprocess.*\" } }";
    let p = forbidding(code_project("[project/*]", &["python"], &["name: a"], &[]), &[("t", law)])
        .with("src/a/application/s.py", "import os, subprocess\n\nsubprocess.run(['ls'])\nos.system('ls')\n")
        .with("src/a/infrastructure/r.py", "import subprocess\nsubprocess.run(['ls'])\n");
    let report = judged_on_disk(&p);
    let found: Vec<(&str, &str)> = report.findings.iter().map(|f| (f.severity.name(), f.trace[0].as_str())).collect();
    println!("実際: 指摘={found:?}");
    assert_eq!(found, [("error", "src/a/application/s.py:3")]);
}

#[test]
fn ac_0006_64_law_without_an_object() {
    let law = "forbid: { kind: relation, subject: { context: a }, predicate: depends_on }";
    let p = forbidding(code_project("[project/*]", &["go"], &["name: a", "name: b"], &[]), &[("t", law)])
        .with("src/a/domain/a.go", &go("domain", &["src/b/domain", "src/other"], ""))
        .with("src/b/domain/b.go", &go("domain", &[], ""))
        .with("src/other/x.go", &go("other", &[], ""));
    assert_eq!(places(&judged_on_disk(&p), "LAW-0001"), ["src/a/domain/a.go:3", "src/a/domain/a.go:4"]);
}

const POLESTAR: &str = "src/ordering/domain/order.go";

/// 手本コード POLESTAR が imports を import する案件。
fn with_polestar(laws: &str, imports: &[&str]) -> SpecProject {
    code_project(laws, &["go"], &SHOPS, &[])
        .with("spec/polestars.yaml", &format!("format: sdh/polestars@1\npolestars:\n  - {{ pattern: aggregate, path: {POLESTAR} }}\n"))
        .with(POLESTAR, &go("domain", imports, ""))
        .with("src/ordering/infrastructure/r.go", &go("infrastructure", &[], ""))
        .with("src/payment/domain/p.go", &go("domain", &[], ""))
}

#[test]
fn ac_0006_56_polestar_with_findings() {
    let laws = "[POLESTAR-CLEAN, LAYER-DIRECTION, CONTEXT-BOUNDARY]";
    let report = judged_on_disk(&with_polestar(laws, &["src/ordering/infrastructure", "src/payment/domain"]));
    let found = of_law(&report, "POLESTAR-CLEAN");
    assert_eq!(found.len(), 2);
    for law in ["LAYER-DIRECTION", "CONTEXT-BOUNDARY"] {
        let original = of_law(&report, law);
        assert_eq!(original.len(), 1);
        let start = format!("手本コード（aggregate）の {POLESTAR} が {law} に違反しています：");
        let polestar = found.iter().find(|f| f.message.starts_with(&start)).unwrap();
        assert_eq!((&polestar.facts, &polestar.trace, polestar.severity.name()), (&original[0].facts, &original[0].trace, "error"));
    }
}

#[test]
fn ac_0006_57_polestar_against_a_project_law() {
    let law = "forbid: { kind: relation, subject: { context: ordering }, predicate: imports_external, object: { target: os/exec } }";
    let report = judged_on_disk(&forbidding(with_polestar("[builtin/*, project/*]", &["os/exec"]), &[("t", law)]));
    let found = messages(&report, "POLESTAR-CLEAN");
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("が LAW-0001 に違反しています："));
}

#[test]
fn ac_0006_58_clean_polestar() {
    let p = with_polestar("[builtin/*]", &[])
        .with("src/payment/domain/p.go", &go("domain", &["src/payment/infrastructure"], ""))
        .with("src/payment/infrastructure/q.go", &go("infrastructure", &[], ""))
        .feature("FEAT-0001", "");
    let report = judged_on_disk(&p);
    assert!(!of_law(&report, "LAYER-DIRECTION").is_empty() && !of_law(&report, "SPEC-BLUR").is_empty());
    assert_eq!(of_law(&report, "POLESTAR-CLEAN").len(), 0);
}
