//! 基点の結果との比較と、`sdh why`。

use sdh::specification::domain::bundle::Stage;
use sdh::verdict::domain::comparison::Comparison;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffStatus};
use sdh::verdict::domain::finding::Finding;
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::domain::report::Report;
use sdh::verdict::presentation::{exit_code, report_json, report_text};

use super::super::support::code_project::{FIELD_FILE, MAP_FILE, code_project, go, go_tests, judged_against, judged_on_disk};
use super::super::support::confirming::{AUTHOR, Confirming};
use super::super::support::judging::{input_of, input_on_disk, judged, of_law};
use super::super::support::planned::{CODE, ORDERING_MODEL, confirm_to_feature, deferred, missing, ordering, report_of, with_coupon};
use super::super::support::spec_project::SpecProject;
use super::super::support::{Output, Workspace};
use super::{blurred, decision, dependency, error, field_examination, reported, with_findings};

const DEVELOPER: &str = "dev@example.invalid";

fn law(id: &str, title: &str, forbid: &str) -> String {
    format!("  - {{ id: {id}, title: {title}, rationale: r, forbid: {{ kind: relation, predicate: depends_on, {forbid} }} }}\n")
}

fn laws(laws: &[String]) -> String {
    format!("format: sdh/laws@1\nlaws:\n{}", laws.concat())
}

/// a のコードの 3 行目が b のコードを import する案件。
fn importing(selected: &str, relations: &[&str]) -> SpecProject {
    code_project(selected, &["go"], &["name: a", "name: b"], relations)
        .with("src/a/domain/a.go", &go("domain", &["src/b/domain"], ""))
        .with("src/b/domain/b.go", &go("domain", &[], ""))
}

const A_USES_B: &str = "id: REL-0001, upstream: b, downstream: a";

#[test]
fn ac_0005_06_project_laws() {
    let both = laws(&[law("LAW-0001", "t", "subject: { context: a }"), law("LAW-0002", "t", "subject: { context: a }")]);
    for (selected, want) in [("[builtin/*]", vec![]), ("[project/*]", vec!["LAW-0001", "LAW-0002"]), ("[project/LAW-0002]", vec!["LAW-0002"])] {
        let report = judged_on_disk(&importing(selected, &[]).with("spec/laws.yaml", &both));
        let found: Vec<&str> = report.findings.iter().map(|f| f.law.as_str()).filter(|law| law.starts_with("LAW-")).collect();
        assert_eq!(found, want, "{selected}");
    }
}

#[test]
fn ac_0005_15_split_of_findings() {
    let same = |at: &str| error("SPEC-ID", "same", at);
    let (a, b, c) = (error("SPEC-ID", "a", "x.yaml:1"), same("x.yaml:9"), same("y.yaml:9"));
    let report = reported(with_findings(vec![b.clone(), c.clone()])).compared_with("HEAD", &[a.clone(), same("x.yaml:3")], &[]);
    let comparison = report.comparison.clone().unwrap();
    println!("実際: 比較={comparison:?}");
    assert_eq!(comparison, Comparison { base: "HEAD".into(), resolved: vec![a], new: vec![c.clone()], continued: vec![b.clone()], interference: vec![] });
    assert_eq!(report.findings, [b, c]);
}

/// git のリポジトリにして、今の内容をコミットする。
fn committed(p: &SpecProject) -> Workspace {
    let w = p.on_disk();
    w.init_git(DEVELOPER).commit_all("base");
    w
}

#[test]
fn ac_0005_16_base_of_exported_files() {
    let p = code_project("[AC-TEST]", &["go"], &["name: a"], &[])
        .feature("FEAT-0001", "status: live\n")
        .with(".gitattributes", "/src export-ignore\n")
        .with("src/a/domain/a_test.go", &go_tests("domain", &["0001_01"]));
    let w = committed(&p);
    w.remove("src/a/domain/a_test.go");
    let state = || (std::fs::read(w.join(".git/index")).unwrap(), w.files());
    let before = state();
    let report = judged_against(w.path(), "HEAD", true);
    assert!(state() == before);
    let found = of_law(&report, "AC-TEST");
    assert_eq!(found.iter().filter(|f| f.severity.name() == "error" && f.message.contains("を確認するテストがありません")).count(), 1);
}

#[test]
fn ac_0005_17_folder_in_a_repository() {
    let w = Workspace::empty();
    for (path, content) in &blurred().files().0 {
        w.write(&format!("app/{path}"), content);
    }
    w.init_git(DEVELOPER).commit_all("base");
    // リポジトリの一番上で、実行ファイルを動かす
    let output = w.sdh(&["check", "--root", "app", "--base", "HEAD"]);
    println!("実際: 終了コード={} 標準出力={} 標準エラー={}", output.code, output.stdout, output.stderr);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    assert!(output.stdout.contains("\n基点 HEAD と比較して：解消 0 件、新規 0 件、継続 2 件\n"));
}

#[test]
fn ac_0005_19_no_spec_at_the_base() {
    let w = Workspace::empty();
    w.write("README.md", "x\n").init_git(DEVELOPER).commit_all("base");
    for (path, content) in &blurred().files().0 {
        w.write(path, content);
    }
    let comparison = judged_against(w.path(), "HEAD", false).comparison.unwrap();
    assert_eq!((comparison.new.len(), comparison.resolved.len(), comparison.continued.len()), (2, 0, 0));
}

/// HEAD を渡して判定する。--base を省いた sdh check での確認は commands.rs にある。
#[test]
fn ac_0005_22_only_old_findings() {
    let invariants = "[{ id: INV-0001, statement: s }, { id: INV-0002, statement: s }]";
    let p = SpecProject::new()
        .with(FIELD_FILE, "format: sdh/field@1\ncontexts: [main]\nlaws: [SPEC-ID]\n")
        .with(super::MODEL, &format!("format: sdh/model@1\ncontext: main\naggregates:\n  - {{ name: Order, root: Order, invariants: {invariants} }}\n"));
    let report = judged_against(committed(&p).path(), "HEAD", true);
    assert_eq!(report_text::text(&report), "結果: 合格（pass）\n\n基点 HEAD と比較して：解消 0 件、新規 0 件、継続 2 件\n");
    assert_eq!(exit_code(report.verdict), 0);
}

#[test]
fn ac_0005_23_added_finding() {
    let map = |pattern: &str| {
        format!(
            "format: sdh/context-map@1\ncontexts:\n  - {{ name: a, status: live }}\n  - {{ name: b, status: live }}\nrelations:\n  - {{ id: REL-0001, upstream: a, downstream: b, pattern: {pattern} }}\n"
        )
    };
    let p = SpecProject::new().with(FIELD_FILE, "format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\n").with(MAP_FILE, &map("customer-supplier"));
    let w = committed(&p);
    w.write(MAP_FILE, map("conformist"));
    let report = judged_against(w.path(), "HEAD", true);
    assert_eq!(report.findings.iter().map(|f| f.law.as_str()).collect::<Vec<_>>(), ["SPEC-LIVE-CHANGE"]);
    assert!(report_text::text(&report).contains("新規 1 件"));
    assert_eq!(exit_code(report.verdict), 1);
}

#[test]
fn ac_0005_24_shared_facts() {
    const SELECTED: &str = "[CONTEXT-BOUNDARY, project/*]";
    let w = committed(&importing(SELECTED, &[]));
    let forbidding = laws(&[law("LAW-0001", "t", "subject: { context: a }, object: { context: b }")]);
    for (path, content) in &importing(SELECTED, &[A_USES_B]).with("spec/laws.yaml", &forbidding).files().0 {
        w.write(path, content);
    }
    let report = judged_against(w.path(), "HEAD", false);
    let comparison = report.comparison.as_ref().unwrap();
    assert_eq!(comparison.interference.len(), 1);
    let pair = &comparison.interference[0];
    assert!(pair.resolved.starts_with("CONTEXT-BOUNDARY：") && pair.new.starts_with("LAW-0001："));
    let gone = &comparison.resolved.iter().find(|f| f.law == "CONTEXT-BOUNDARY").unwrap().facts;
    let shared: Vec<_> = comparison.new.iter().flat_map(|f| &f.facts).filter(|id| gone.contains(id)).cloned().collect();
    assert!(!shared.is_empty());
    assert_eq!(pair.shared_facts, shared);
    let text = report_text::text(&report);
    let mut lines = text.lines().skip_while(|line| !line.starts_with("基点 HEAD と比較して："));
    let ids = shared.iter().map(|id| id.as_str()).collect::<Vec<_>>().join("・");
    let want = format!("  干渉の候補：「{}」が解消し、「{}」が生じた（同じ観測事実 {ids}）", pair.resolved, pair.new);
    assert_eq!(lines.nth(1), Some(want.as_str()));
}

#[test]
fn ac_0005_25_no_interference() {
    let (one, other) = (dependency("a", "b"), dependency("a", "c"));
    let on = |law: &str, message: &str, fact: &super::Fact| Finding { facts: vec![fact.id().clone()], ..error(law, message, "src/a.go:3") };
    let same_law = Comparison::of("HEAD", (&[on("LAW-0001", "x", &one)], &[]), (&[on("LAW-0001", "y", &one)], &[]));
    let other_fact = Comparison::of("HEAD", (&[on("LAW-0001", "x", &one)], &[]), (&[on("LAW-0002", "y", &other)], &[]));
    for comparison in [same_law, other_fact] {
        println!("実際: 比較={comparison:?}");
        assert_eq!((comparison.resolved.len(), comparison.new.len(), comparison.interference.len()), (1, 1, 0));
    }
}

/// 確認の結果を値で渡す。記録のある案件での確認は commands.rs にある。
#[test]
fn ac_0005_46_approved_field() {
    let signoff = |stage, kind, status| {
        let mut state = field_examination(status);
        (state.bundle, state.kind) = (sdh::specification::domain::bundle::BundleName::of_stage(stage), kind);
        state
    };
    let field = |model: SignoffKind, status: SignoffStatus| {
        let signoffs = vec![signoff(Stage::Field, SignoffKind::Examination, status), signoff(Stage::Model, model, status)];
        let json = report_json::json(&judged(&JudgeInput { signoffs, ..input_of(&SpecProject::new()) }));
        println!("実際: JSON={json}");
        ["examined", "approved"].map(|key| json.contains(&format!("\"{key}\": true")))
    };
    assert_eq!(field(SignoffKind::Approval, SignoffStatus::Valid), [true, true]);
    assert_eq!(field(SignoffKind::Approval, SignoffStatus::Stale), [false, false]);
    assert_eq!(field(SignoffKind::Examination, SignoffStatus::Valid), [true, true]);
}

/// `sdh why` を、実行ファイルで動かす。
fn sdh_why(w: &Workspace, args: &[&str]) -> Output {
    let output = w.sdh(&[&["why"], args].concat());
    println!("実際: why {args:?} 終了コード={} 標準出力={} 標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

const A_GO: &str = "src/a/domain/a.go:3";

#[test]
fn ac_0005_40_grounds_of_a_finding() {
    let forbidding = laws(&[law("LAW-0001", "t", "subject: { context: a }")]);
    let p = importing("[project/*]", &[]).with("spec/laws.yaml", &forbidding);
    let w = p.with("src/a/application/x.go", &go("application", &["src/b/domain"], "")).on_disk();
    let one = sdh_why(&w, &["--law", "LAW-0001", "--at", A_GO]);
    let lines: Vec<&str> = one.stdout.lines().collect();
    assert_eq!(lines.iter().filter(|line| line.starts_with("[LAW-0001] ")).count(), 1);
    assert!(lines[0].ends_with("（inner-gap、主張の強さ：verified）"));
    let id = lines[1].trim_start().strip_prefix("観測事実 F-").and_then(|rest| rest.split('：').next()).unwrap();
    assert!(id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit()));
    assert!(lines[2].contains(&format!("出どころ：{A_GO}（telescope、")));
    let report = judged(&input_on_disk(w.path()));
    let finding = of_law(&report, "LAW-0001").into_iter().find(|f| f.trace[0] == A_GO).unwrap();
    assert_eq!(lines.iter().filter(|line| line.trim_start().starts_with("位置：")).count(), finding.trace.len());
    assert_eq!(one.code, 0);
    let all = sdh_why(&w, &["--law", "LAW-0001"]);
    assert_eq!((all.code, all.stdout.matches("[LAW-0001] ").count()), (0, 2));
}

#[test]
fn ac_0005_41_no_such_finding() {
    let w = importing("[project/*]", &[]).with("spec/laws.yaml", &laws(&[law("LAW-0001", "t", "subject: { context: a }")])).on_disk();
    let nowhere = sdh_why(&w, &["--law", "LAW-0001", "--at", "nowhere:1"]);
    assert_eq!((nowhere.code, nowhere.stdout.as_str(), nowhere.stderr.trim_end()), (1, "", "その法則と位置の指摘はありません"));
    let usage = sdh_why(&w, &[]);
    assert_eq!((usage.code, usage.stdout.as_str(), usage.stderr.trim_end()), (2, "", "使い方: sdh why --law <法則> [--at <位置>]"));
}

#[test]
fn ac_0005_47_grounds_with_a_counterexample() {
    let model = |context: &str, applied_at: &str| {
        format!("format: sdh/model@1\ncontext: {context}\nvalue_objects:\n  - name: Money\n    convention: {{ rounding: half_up, applied_at: {applied_at} }}\n")
    };
    let translation = "{ id: TR-0001, value: Money, source: raw, from: { rounding: half_up, applied_at: per_line }, to: { rounding: half_up, applied_at: per_total }, rationale: r }";
    let (path, text) = decision("ADR-0001", "[FLOW-THROUGH]");
    let w = SpecProject::new()
        .with(FIELD_FILE, "format: sdh/field@1\ncontexts: [a, b]\nlaws: [FLOW-THROUGH]\n")
        .with(
            MAP_FILE,
            &format!(
                "format: sdh/context-map@1\ncontexts: [{{ name: a }}, {{ name: b }}]\nrelations:\n  - {{ id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier, carries: [Money], rationale: r, translations: [{translation}] }}\n"
            ),
        )
        .with("spec/contexts/a/model.yaml", &model("a", "per_line"))
        .with("spec/contexts/b/model.yaml", &model("b", "per_total"))
        .with(
            "spec/flows/FLOW-0001.yaml",
            "format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\nsteps:\n  - { context: a }\n  - { context: b, via: REL-0001 }\nend_to_end:\n  - { id: E2E-0001, statement: s, tolerance: 0, rationale: r }\n",
        )
        .with(&path, &text)
        .on_disk();
    let all = sdh_why(&w, &["--law", "FLOW-THROUGH"]);
    let lines: Vec<&str> = all.stdout.lines().collect();
    let numbers = lines[1].strip_prefix("  反例：map[a:").and_then(|rest| rest.strip_suffix("]]")).unwrap();
    let (a, rest) = numbers.split_once(" b:").unwrap();
    let (b, amounts) = rest.split_once(" lines:[").unwrap();
    assert!([a, b].into_iter().chain(amounts.split(' ')).all(|number| number.parse::<f64>().is_ok()));
    assert!(lines[2].starts_with("  設計判断 ADR-0001"));
    assert!(lines[3].starts_with("  観測事実 F-"));
    let report = judged(&input_on_disk(w.path()));
    assert_eq!(of_law(&report, "FLOW-THROUGH")[0].trace, ["spec/flows/FLOW-0001.yaml:2", "spec/flows/FLOW-0001.yaml:9"]);
    let second = sdh_why(&w, &["--law", "FLOW-THROUGH", "--at", "spec/flows/FLOW-0001.yaml:9"]);
    assert_eq!((second.code, second.stderr.trim_end()), (1, "その法則と位置の指摘はありません"));
}

/// 案件を、確かめたい状態にする処理。
type Prepare<'a> = &'a dyn Fn(&Confirming);
/// まだ無い名前の、エラーの数と保留の数。
type Missing = (usize, usize);

/// 基点の状態にしてコミットし、今の状態に変えてから、基点と比べて判定する。
/// were は、基点と今の順。その状態を用意できたことを確かめる。
fn planned_between(p: &SpecProject, base: Prepare, now: Prepare, were: [Missing; 2], new_only: bool) -> Report {
    let c = Confirming::new(p);
    let state = || {
        let report = report_of(c.0.path());
        (missing(&report).len(), deferred(&report).len())
    };
    base(&c);
    c.commit_as(AUTHOR);
    assert_eq!(state(), were[0], "基点");
    now(&c);
    assert_eq!(state(), were[1], "今");
    judged_against(c.0.path(), "HEAD", new_only)
}

fn to_field(c: &Confirming) {
    c.confirmed(&["field"]);
}

const COUPON_TYPE: &str = "package domain\n\ntype Order struct{}\n\ntype Coupon struct{}\n";

#[test]
fn ac_0005_48_deferred_findings_at_the_base() {
    let with_name = with_coupon(ordering());
    let undo = |c: &Confirming| c.0.remove("spec/approvals/feature.yaml");
    let write_code = |c: &Confirming| {
        c.0.write(CODE, COUPON_TYPE);
    };
    let add_name = |c: &Confirming| c.replace(ORDERING_MODEL, "root: Order }\n", "root: Order }\n  - { name: Coupon, root: Coupon }\n");
    let (error, deferral, none) = ((1, 0), (0, 1), (0, 0));
    let cases: [(&SpecProject, Prepare, Prepare, [Missing; 2], usize); 4] = [
        (&with_name, &to_field, &confirm_to_feature, [deferral, error], 1),
        (&with_name, &confirm_to_feature, &undo, [error, deferral], 0),
        (&with_name, &to_field, &write_code, [deferral, none], 0),
        (&ordering(), &to_field, &add_name, [none, deferral], 0),
    ];
    for (i, (p, base, now, were, continued)) in cases.into_iter().enumerate() {
        let report = planned_between(p, base, now, were, false);
        let comparison = report.comparison.as_ref().unwrap();
        let count = |findings: &[Finding]| findings.iter().filter(|f| f.law == "MODEL-CODE-NAME").count();
        assert_eq!((count(&comparison.new), count(&comparison.resolved), count(&comparison.continued)), (0, 0, continued), "{} 通り目", i + 1);
        assert!(comparison.interference.is_empty());
    }
}

#[test]
fn ac_0005_49_new_errors_and_deferred_findings() {
    let known = planned_between(&with_coupon(ordering()), &to_field, &confirm_to_feature, [(0, 1), (1, 0)], true);
    assert_eq!(of_law(&known, "MODEL-CODE-NAME").len(), 0);
    assert_eq!(exit_code(known.verdict), 0);
    let remove_type = |c: &Confirming| {
        c.0.write(CODE, "package domain\n\ntype Order struct{}\n");
    };
    let removed = planned_between(&with_coupon(ordering()).with(CODE, COUPON_TYPE), &confirm_to_feature, &remove_type, [(0, 0), (1, 0)], true);
    assert_eq!(of_law(&removed, "MODEL-CODE-NAME").len(), 1);
    assert_eq!(exit_code(removed.verdict), 1);
}
