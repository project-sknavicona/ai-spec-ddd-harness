//! FEAT-0015-DECISION の受入テスト：要判断事項と、対処・受容の記録。
//! ここにあるのは、要判断事項を求める判定（verdict）の分。対処と受容を記録するコマンドは confirmation が担当する。

use regex::Regex;
use sdh::attestation::domain::lint::Lint;
use sdh::specification::domain::bundle::{BundleName, bundle_names};
use sdh::verdict::application::decision_points::decision_points;
use sdh::verdict::application::judge::judge;
use sdh::verdict::domain::confirmed::LeftFindingAnswer;
use sdh::verdict::domain::decision_point::DecisionPoint;
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::presentation::decision_text::{decision_key_text, decision_points_text};

use super::support::code_project::{FIELD_FILE, MAP_FILE};
use super::support::confirming::Confirming;
use super::support::judging::input_of;
use super::support::spec_project::SpecProject;
use super::support::{Output, enter, repo_file};

mod example;
mod field_strategy;
mod model_feature;
mod titles;
mod verify_change;

use example::{
    BOUNDARIES, change_points, clean_field, every_change_rule, every_feature_rule, every_field_rule,
    every_model_rule, every_strategy_rule, every_verify_rule, feature, left, lint_with, missing_receipt, reasons,
    requirements, unrelated,
};

const FEATURE: &str = "spec/features/FEAT-0001.yaml";
const MODEL: &str = "spec/contexts/main/model.yaml";

/// 入力から、工程成果物の要判断事項を求める。
fn points_of(input: &JudgeInput, bundle: &str) -> Vec<DecisionPoint> {
    let points = decision_points(input, &judge(input), &BundleName::parse(bundle).unwrap()).unwrap();
    println!("実際: {bundle} の要判断事項={points:#?}");
    points
}

fn points(project: &SpecProject, bundle: &str) -> Vec<DecisionPoint> {
    points_of(&input_of(project), bundle)
}

fn keys(points: &[DecisionPoint]) -> Vec<String> {
    points.iter().map(|p| p.key.to_string()).collect()
}

/// 規則 rule の鍵だけ。出る順。
fn keys_of(points: &[DecisionPoint], rule: &str) -> Vec<String> {
    points.iter().filter(|p| p.key.rule() == rule).map(|p| p.key.to_string()).collect()
}

/// 1 つだけある、規則 rule の項目。
fn only<'a>(points: &'a [DecisionPoint], rule: &str) -> &'a DecisionPoint {
    let found: Vec<&DecisionPoint> = points.iter().filter(|p| p.key.rule() == rule).collect();
    assert_eq!(found.len(), 1, "{rule} の件数");
    found[0]
}

fn items(point: &DecisionPoint) -> Vec<&str> {
    point.items.iter().map(|item| item.text.as_str()).collect()
}

fn evidence<'a>(point: &'a DecisionPoint, name: &str) -> Option<&'a str> {
    point.evidence.iter().find(|(n, _)| n == name).map(|(_, value)| value.as_str())
}

const ALSO: &str = "ほかの決定にも出る要素（合わせて判断する）";

/// 詳細（FEAT-0015-DECISION.md）に書いてある、規則ごとの文。
struct Texts(String);

impl Texts {
    fn read() -> Texts {
        Texts(repo_file("spec/detail/FEAT-0015-DECISION.md"))
    }

    /// 規則の節の、label で始まる行の文。書いた順。
    fn of(&self, rule: &str, label: &str) -> Vec<&str> {
        let (_, section) = self.0.split_once(&format!("\n### {rule}\n")).unwrap_or_else(|| panic!("{rule} の節が無い"));
        let section = section.split("\n#").next().unwrap();
        let lines = section.lines().filter(|line| line.starts_with(&format!("- {label}")));
        lines.map(|line| line.split_once("`` ").unwrap().1.rsplit_once(" ``").unwrap().0).collect()
    }

    /// 規則の nth 番目の題名の 〈…〉 に、前から順に値を入れたもの。
    fn title(&self, rule: &str, nth: usize, values: &[&str]) -> String {
        let mut parts = self.of(rule, "題名")[nth].split('〈');
        let mut text = parts.next().unwrap().to_string();
        let mut values = values.iter();
        for part in parts {
            text += values.next().expect("入れる値が足りない");
            text += part.split_once('〉').unwrap().1;
        }
        assert!(values.next().is_none(), "{rule} に入れる値が多い");
        text
    }

    /// 勧める案が、詳細の文と同じか。勧める案が 2 種類ある規則は、題名の番号と同じ番号のもの（F3 は、理由が書いてあれば 2 番目）。
    /// 〈…〉 には、どの文字があってもよい。
    fn has_advice(&self, point: &DecisionPoint, title: usize) -> bool {
        let hole = Regex::new("〈[^〉]*〉").unwrap();
        let written = self.of(point.key.rule(), "勧める案");
        let nth = if point.key.rule() == "F3" { usize::from(evidence(point, "書いてある理由").is_some()) } else { title };
        let pattern: Vec<String> = hole.split(written[nth.min(written.len() - 1)]).map(regex::escape).collect();
        Regex::new(&format!("^{}$", pattern.join(".*"))).unwrap().is_match(&point.advice)
    }
}

/// sdh resolve を、入口から実行する。
fn resolve(c: &Confirming, bundle: &str) -> Output {
    let output = enter(&["resolve", "--root", c.0.path().to_str().unwrap(), bundle], "");
    println!("実際: sdh resolve {bundle}={output:?}");
    output
}

#[test]
fn ac_0015_01_key() {
    let project = clean_field().replacing(FIELD_FILE, "external_contracts: []\nenvironment_contracts: []\nout_of_field: []\n", "environment_contracts: []\nout_of_field: [{ item: 決済, reason: r }]\n");
    let c = Confirming::new(&project);
    let before = c.0.files();
    let first = resolve(&c, "field");
    assert_eq!((first.code, first.stderr.as_str()), (0, ""));
    let lines: Vec<&str> = first.stdout.lines().filter(|line| !line.starts_with(' ')).collect();
    assert_eq!(lines, ["決めること 1　F6:field-out", "決めること 2　F8:field-uses"]);
    assert_eq!(first, resolve(&c, "field"));
    assert!(!c.exists("spec/resolutions"));
    assert_eq!(c.0.files(), before);
}

#[test]
fn ac_0015_02_key() {
    let of = |items: &str| points(&clean_field().replacing(FIELD_FILE, "out_of_field: []", &format!("out_of_field: [{items}]")), "field");
    let (one, two) = (of("{ item: x, reason: r }"), of("{ item: x, reason: r }, { item: y, reason: r }"));
    assert_ne!(only(&one, "F6").title, only(&two, "F6").title);
    assert_eq!((keys(&one), keys(&two)), (vec!["F6:field-out".to_string()], vec!["F6:field-out".to_string()]));
}

/// 規則の名前を、出た順に並べる。続けて出る同じ規則は 1 つにする。
fn rules(points: &[DecisionPoint]) -> String {
    let mut rules: Vec<&str> = points.iter().map(|p| p.key.rule()).collect();
    rules.dedup();
    rules.join("・")
}

#[test]
fn ac_0015_03_key() {
    assert_eq!(rules(&points(&every_field_rule(), "field")), "F1・F2・F3・F4・F5・F6・F7・F8・F10");
    let contract = "laws: [project/*]\nexternal_contracts: [{ name: x, kind: api, provider: p }]\n";
    let unused = every_field_rule().replacing(FIELD_FILE, "laws: [project/*]\n", contract);
    assert_eq!(rules(&points(&unused, "field")), "F1・F2・F3・F4・F5・F6・F7・F9・F10");
    assert_eq!(rules(&points(&every_strategy_rule(), "strategy")), "S2・S3・S4・S5・S6・S8・S9・S7");
    let unrelated = every_strategy_rule().with(MAP_FILE, "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n  - { name: b }\n");
    assert_eq!(rules(&points(&unrelated, "strategy")), "S1・S4・S5・S6・S8・S9・S7");
    assert_eq!(rules(&points_of(&every_model_rule(), "model")), "M1・M3・M4・M5・M2");
    assert_eq!(rules(&points(&every_feature_rule(), "feature")), "R1・R2・R3・R10・R5・R7・R6・R8・R4・R9");
    let mut missing = missing_receipt();
    missing.receipt.as_mut().unwrap().uncommitted = vec!["src/a.rs".into()];
    missing.left_findings = vec![left(LeftFindingAnswer::Open)];
    assert_eq!(rules(&points_of(&missing, "verify")), "V1・V5・V4");
    assert_eq!(rules(&points_of(&every_verify_rule(None), "verify")), "V2・V3・V6・V10・V7・V8・V5・V4");
    assert_eq!(rules(&points_of(&every_verify_rule(Some(lint_with("error", 1))), "verify")), "V2・V3・V6・V10・V7・V9・V5・V4");
    assert_eq!(rules(&change_points(&every_change_rule())), "C1・C2・C3・C4");
}

#[test]
fn ac_0015_04_key() {
    let c = Confirming::new(&clean_field());
    let none = resolve(&c, "field");
    assert_eq!((none.code, none.stderr.as_str()), (0, ""));
    assert!(none.stdout.contains("の要判断事項の一覧に、決めることはありません"));
    let missing = resolve(&c, "change:CHG-9999");
    assert_eq!((missing.code, missing.stdout.as_str()), (2, ""));
    assert!(missing.stderr.contains("変更要求 CHG-9999 がありません"));
}

#[test]
fn ac_0015_05_key() {
    let points = points(&requirements(&["id: REQ-0001-01, ears: e, touches: { context: main }".to_string()]), "feature");
    assert_eq!(keys(&points), ["R1:req-REQ-0001-01", "R2:req-REQ-0001-01"]);
    assert_eq!(evidence(&points[0], ALSO), Some("REQ-0001-01（決めること 2 にも出ています）"));
    assert_eq!(evidence(&points[1], ALSO), Some("REQ-0001-01（決めること 1 にも出ています）"));
}

#[test]
fn ac_0015_70_key() {
    let points = points(&clean_field().replacing(FIELD_FILE, "include: [src/**]", "include: [tools/**, scripts/**]"), "field");
    assert_eq!(keys(&points), ["F1:field-scope", "F1:field-scope"]);
    assert!(points[0].title.contains("`tools/**`") && points[1].title.contains("`scripts/**`"));
}

#[test]
fn ac_0015_72_key() {
    let points = points(&every_strategy_rule(), "strategy");
    let promises: Vec<&DecisionPoint> = points.iter().filter(|p| p.key.to_string() == "S4:sec-e2e-FLOW-0001").collect();
    assert_eq!(promises.len(), 2);
    assert_eq!(evidence(promises[0], "共通の理由"), Some("監査の求め"));
    assert_eq!(items(promises[1]), ["E2E-0002（許容差 0（ずれを許さない））：一致する"]);
}

#[test]
fn ac_0015_73_key() {
    // touches の無い要求が 31 件（R5）、そのうち受入基準の無いものが 30 件（R2）、理由の無いものが 1 件（R1）
    let line = |i: usize| match i {
        1 => "id: REQ-0001-01, ears: e".to_string(),
        _ => format!("id: REQ-0001-{i:02}, ears: e, rationale: 理由{i}"),
    };
    let list: Vec<String> = (1..=31).map(line).collect();
    let points = points(&SpecProject::new().with(FEATURE, &feature("FEAT-0001", "purpose: p\n", &list, &[("AC@0001-31", "REQ-0001-31")])), "feature");
    let counts: Vec<(&str, usize)> = points.iter().map(|p| (p.key.rule(), p.items.len())).collect();
    assert_eq!(counts, [("R1", 1), ("R2", 30), ("R5", 31)]);
    assert_eq!(evidence(&points[0], ALSO), Some("REQ-0001-01（決めること 2 にも出ています）"));
    assert_eq!(evidence(&points[1], ALSO), Some("REQ-0001-01（決めること 1 にも出ています）"));
    assert_eq!(evidence(&points[2], ALSO), None);
}

/// 期待する、鍵と、詳細の題名の番号（0 から）と、題名に入れる値。
type Want<'a> = (&'a str, usize, &'a [&'a str]);

/// 鍵と題名の一覧と、勧める案が、詳細の文と 1 文字も違わないことを確かめる。
fn check_texts(points: &[DecisionPoint], want: &[Want]) {
    let texts = Texts::read();
    let listed: String = points.iter().enumerate().map(|(i, p)| decision_key_text(i + 1, p)).collect();
    println!("実際: 一覧={listed}");
    let lines = want.iter().enumerate().map(|(i, (key, nth, values))| {
        let rule = key.split(':').next().unwrap();
        format!("決めること {}　{key}\n  {}\n", i + 1, texts.title(rule, *nth, values))
    });
    assert_eq!(listed, lines.collect::<String>());
    for (point, (_, title, _)) in points.iter().zip(want) {
        assert!(texts.has_advice(point, *title), "{} の勧める案：{}", point.key, point.advice);
    }
}

#[test]
fn ac_0015_78_text_of_field_and_strategy() {
    check_texts(
        &points(&every_field_rule(), "field"),
        &[
            ("F1:field-scope", 0, &["tools/**"]),
            ("F2:field-row-b", 0, &["b"]),
            ("F3:field-map-3", 0, &["src/old/**", "src/{コンテキスト}/{層}/**", "注文（a）", "domain"]),
            ("F4:field-reader-cobol", 0, &["1"]),
            ("F5:field-laws", 0, &[]),
            ("F6:field-out", 0, &["2"]),
            ("F7:field-out-2", 0, &["2", "201"]),
            ("F8:field-uses", 0, &[]),
            ("F10:field-environment", 0, &[]),
        ],
    );
    let unlisted = clean_field()
        .replacing(FIELD_FILE, "contexts: [main]", "contexts: []")
        .replacing(FIELD_FILE, "external_contracts: []", "external_contracts: [{ name: x, kind: api, provider: p }]");
    check_texts(&points(&unlisted, "field"), &[("F2:field-row-main", 1, &["main"]), ("F9:field-uses", 0, &["1"])]);
    check_texts(
        &points(&every_strategy_rule(), "strategy"),
        &[
            ("S2:cm-ctx-c", 0, &["c"]),
            ("S3:tr-TR-0001", 0, &["a", "b", "Money", "rounding", "TR-0001"]),
            ("S4:sec-e2e-FLOW-0001", 0, &["2", "3"]),
            ("S4:sec-e2e-FLOW-0001", 1, &["FLOW-0001", "流れ", "1"]),
            ("S5:sheet-flows", 0, &["1"]),
            ("S6:term-注文", 0, &["2"]),
            ("S8:cm-why", 0, &["名前・目的と、作る背景"]),
            ("S9:sec-public", 0, &[]),
            (BOUNDARIES, 0, &["3", "1"]),
        ],
    );
    check_texts(&points(&unrelated(), "strategy"), &[("S1:cm-map", 0, &["2"]), (BOUNDARIES, 0, &["2", "0"])]);
}

/// 根拠の名前と値が、詳細の文のとおりであることを確かめる。
fn check_evidence(point: &DecisionPoint, want: &[(&str, &str)]) {
    for (name, value) in want {
        assert_eq!(evidence(point, name), Some(*value), "{} の根拠「{name}」", point.key);
    }
}

#[test]
fn ac_0015_78_evidence() {
    let field = points(&every_field_rule(), "field");
    check_evidence(only(&field, "F3"), &[("この対応", "src/old/** → a / domain"), ("書いてある理由", "移す前の場所")]);

    let strategy = points(&every_strategy_rule(), "strategy");
    let shared = strategy.iter().find(|p| p.key.rule() == "S4").unwrap();
    let no_other = "補足に、共通の理由とは別の決定を書いた約束はありません（理由の文に書かれていない決定は、sdh コマンドでは見つけられない）";
    check_evidence(shared, &[("共通の理由", "監査の求め"), ("許容差", "0（ずれを許さない）"), ("先に読むもの", no_other)]);
    assert!(shared.advice.contains("一覧は ID の順。補足の理由は、共通の理由を前提に追加した、その約束だけの説明。"), "{}", shared.advice);

    let other = |n: usize| format!("補足に、共通の理由とは別の決定を書いた要素 {n} 件は、この次の決めることで、1 件ずつ問います（この一覧には入れていません）");
    let count = |kind: &str, n: usize| format!("{kind} 3 件（そのうち {n} 件は、共通の理由に、その要素だけの補足を追加しています）");
    let model = points_of(&every_model_rule(), "model");
    check_evidence(only(&model, "M4"), &[("共通の理由", "旧版と同じ"), ("内訳", &count("不変条件", 1)), ("別に問うもの", &other(1))]);
    let feature = points(&every_feature_rule(), "feature");
    check_evidence(only(&feature, "R6"), &[("共通の理由", "旧版と同じ"), ("内訳", &count("要求", 1)), ("別に問うもの", &other(1))]);
    let decided = points(&reasons(&["旧版と同じ", "旧版と同じ", "旧版と同じ", "旧版と同じ・ADR-0002"]), "model");
    check_evidence(only(&decided, "M4"), &[("内訳", &count("不変条件", 0))]);
    assert_eq!(evidence(only(&decided, "M4"), "別に問うもの"), None);
    check_evidence(
        only(&feature, "R7"),
        &[
            ("種類ごとの件数（危うい順。1 件が複数に入ることがある）", "パスワード無しの sudo 1 件"),
            ("語を含むだけの要求", "ほかに 1 件（sudo・パスワードなどの語を含むが、権限を広げる設定ではないもの。一覧には出さない。気になれば詳細で読む）"),
        ],
    );
}

#[test]
fn ac_0015_78_text_of_model_and_feature() {
    check_texts(
        &points_of(&every_model_rule(), "model"),
        &[
            ("M1:inv-INV-0001", 0, &["1"]),
            ("M3:sec-polestars", 0, &[]),
            ("M4:sheet-summary", 0, &["3"]),
            ("M5:inv-INV-0003", 0, &["1"]),
            ("M2:inv-INV-0005", 1, &["1", "不変条件", "3", "不変条件"]),
        ],
    );
    let added = reasons(&["旧版と同じ", "旧版と同じ", "旧版と同じ", "旧版と同じ・ADR-0002"]);
    let want = ["1", "不変条件", "3", "不変条件", "ADR-0002"];
    check_texts(&points(&added, "model"), &[("M4:sheet-summary", 0, &["3"]), ("M2:inv-INV-0004", 0, &want)]);
    check_texts(
        &points(&every_feature_rule(), "feature"),
        &[
            ("R1:req-REQ-0001-01", 0, &["1"]),
            ("R2:req-REQ-0001-01", 0, &["1"]),
            ("R3:feat-flows", 0, &["1"]),
            ("R10:req-REQ-0001-01", 0, &["1"]),
            ("R5:req-REQ-0001-01", 0, &["1"]),
            ("R7:req-REQ-0001-02", 0, &["1", "1"]),
            ("R6:sheet-summary", 0, &["3"]),
            ("R8:req-REQ-0001-03", 0, &["1"]),
            ("R4:req-REQ-0001-05", 1, &["1", "要求", "3", "要求"]),
            ("R9:why-FEAT-0001", 0, &["1"]),
        ],
    );
}

#[test]
fn ac_0015_78_text_of_verify_and_change() {
    check_texts(&points_of(&missing_receipt(), "verify"), &[("V1:verify-receipt", 0, &[])]);
    let lints: [(Option<Lint>, Want); 2] =
        [(None, ("V8:verify-receipt", 0, &[])), (Some(lint_with("error", 2)), ("V9:verify-receipt", 0, &["2", "2", "0"]))];
    for (lint, want) in lints {
        check_texts(
            &points_of(&every_verify_rule(lint), "verify"),
            &[
                ("V2:verify-receipt", 0, &[]),
                ("V3:verify-notpass", 0, &["1"]),
                ("V6:verify-receipt", 0, &["1"]),
                ("V10:verify-receipt", 0, &["1"]),
                ("V7:verify-receipt", 0, &[]),
                want,
                ("V5:verify-receipt", 0, &["1"]),
                ("V4:verify-review", 0, &["1"]),
            ],
        );
    }
    check_texts(
        &change_points(&every_change_rule()),
        &[
            ("C1:chg-CHG-0001", 0, &["1"]),
            ("C2:chg-CHG-0001", 0, &["1"]),
            ("C3:chg-CHG-0001", 0, &["縮小", "shrink"]),
            ("C4:chg-CHG-0001", 0, &[]),
        ],
    );
}

#[test]
fn ac_0015_79_text() {
    let project = clean_field().replacing(FIELD_FILE, "out_of_field: []", "out_of_field: [{ item: 決済, reason: r }]");
    let text = decision_points_text(&points(&project, "field"));
    println!("実際: 出力={text}");
    let texts = Texts::read();
    let advice = texts.of("F6", "勧める案")[0];
    assert_eq!(text, format!("\n1. 次の 1 件は、sdh コマンドが検査しません。検査しないまま進めてよいですか。\n   - 決済\n   勧める案：{advice}\n"));
    let text = decision_points_text(&points(&clean_field().replacing(FIELD_FILE, "laws: [builtin/*]", "laws: [project/*]"), "field"));
    assert!(text.starts_with("\n1. 組み込みの法則（builtin/*）を使いません。\n   laws: project/*\n   勧める案："));
}

/// どの工程成果物でも、同じ入力なら、同じ要判断事項になる。
#[test]
fn points_depend_only_on_the_input() {
    let input = input_of(&every_change_rule());
    let report = judge(&input);
    for name in bundle_names(&input.spec) {
        let ask = || decision_points(&input, &report, &name).unwrap();
        println!("実際: {name}={:?}", keys(&ask()));
        assert_eq!(ask(), ask());
    }
}
