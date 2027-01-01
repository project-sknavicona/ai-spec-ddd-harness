//! FEAT-0XAYH0KW-RISK の受入テスト：AI が許容しなかったリスクの容認と、残ったリスクの表示。

use sdh::confirmation::domain::level::FindingLevel;
use sdh::confirmation::domain::risk::{AcceptedRisk, RiskRecords};
use sdh::confirmation::infrastructure::record_files::RecordFiles;
use sdh::foundation::infrastructure::clock::today;

use super::feat_0017_gate::project::{Confirmed, bash, denied, write_to};
use super::feat_0028_complete::{acceptable, ago, awaiting, marked, started};
use super::support::confirming::*;
use super::support::{Output, enter};

const RISKS: &str = "spec/risks.yaml";
const A: &str = AUTHOR;
const S1: &str = "STORY-0001";
const NOT_HUMAN: &str = "人の端末でだけ実行できます";

fn project() -> Confirming {
    Confirming::new(&full_project())
}

fn not_human() -> Result<(), String> {
    Err(NOT_HUMAN.into())
}

fn accept(c: &Confirming, args: &[&str], answer: &str) -> Output {
    c.run(A, &[&["accept"], args].concat(), answer)
}

fn without_terminal(c: &Confirming, args: &[&str]) -> Output {
    c.run_where(A, &[&["accept"], args].concat(), "", &not_human)
}

/// --risk の指定。
fn risk_args<'a>(content: &'a str, at: &'a str, level: &'a str, reason: &'a str) -> Vec<&'a str> {
    vec!["--risk", content, "--at", at, "--level", level, "--reason", reason]
}

fn risk(content: &str, position: &str, level: &str, until: &str) -> AcceptedRisk {
    let text = String::from;
    AcceptedRisk { content: text(content), position: text(position), level: text(level), reason: text("理由"), by: text(A), at: ago(1), until: text(until) }
}

fn save(c: &Confirming, risks: Vec<AcceptedRisk>) {
    let mut records = RiskRecords::default();
    records.replace(risks);
    RecordFiles::new(c.0.path()).save_risks(&records).unwrap();
}

fn saved(c: &Confirming) -> Vec<AcceptedRisk> {
    let records = RecordFiles::new(c.0.path()).risks().unwrap();
    println!("実際: {RISKS}={:?}", records.risks);
    records.risks
}

/// AI レビューの記録を、日時を決めて書く。
fn review(c: &Confirming, name: &str, at: &str, findings: &[&str]) {
    let findings: String = findings.iter().map(|f| format!("      - {f}\n")).collect();
    let text = format!(
        "format: sdh/review@1\nbundle: {name}\nround: 1\nat: \"{at}\"\ntool_version: \"1\"\nfiles: []\nreviews:\n  - reviewer: spec-reviewer\n    findings:\n{findings}"
    );
    c.0.write(&format!("spec/reviews/{name}.yaml"), text);
}

fn finding(summary: &str, level: &str, resolution: &str) -> String {
    let reason = if resolution == "open" { "" } else { ", reason: r" };
    format!("{{ summary: {summary}, level: {level}, basis: confirmed, resolution: {resolution}{reason} }}")
}

/// 反対票と賛成票の concerns を持つ、合議の記録を書く。
fn panel(c: &Confirming, name: &str, at: &str) {
    let text = format!(
        "format: sdh/panel@1\nbundle: {name}\nstory: {S1}\ndelegation: \"{at}\"\nround: 1\nresult: passed\nat: \"{at}\"\ntool_version: \"1\"\nfiles: []\nvotes:\n  - {{ panelist: p1, stance: skeptic, vote: reject, reason: r, concerns: [\"Medium: 休日を数えない\"] }}\n  - {{ panelist: p2, stance: neutral, vote: approve, reason: r, concerns: [\"Medium：返却日が空の場合が無い\", 表の順] }}\n"
    );
    c.0.write(&format!("spec/panels/{name}.yaml"), text);
}

fn complete(c: &Confirming, args: &[&str], answer: &str) -> Output {
    c.run(A, &[&["complete"], args].concat(), answer)
}

fn status(c: &Confirming) -> String {
    let output = enter(&["status", "--root", c.0.path().to_str().unwrap()], "");
    println!("実際: sdh status\n{}{}", output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    output.stdout
}

fn assert_has(text: &str, wanted: &[&str], unwanted: &[&str]) {
    for w in wanted {
        assert!(text.contains(w), "「{w}」がない");
    }
    for u in unwanted {
        assert!(!text.contains(u), "「{u}」がある");
    }
}

#[test]
fn ac_0xayh0kw_01_accept() {
    let c = project();
    c.confirmed(&["field"]);
    let mut args = risk_args("期限の日が休日の場合を数えない", "spec/features/FEAT-0001.yaml", "Medium", "月に1回も起きない");
    args.extend(["--until", "2999-12-31", "-y"]);
    let output = accept(&c, &args, "");
    assert_eq!(output.code, 0);
    assert_has(&output.stdout, &[RISKS], &[]);
    let risks = saved(&c);
    let r = &risks[0];
    assert_eq!(risks.len(), 1);
    assert_eq!((r.content.as_str(), r.position.as_str()), ("期限の日が休日の場合を数えない", "spec/features/FEAT-0001.yaml"));
    assert_eq!((r.level.as_str(), r.reason.as_str(), r.by.as_str(), r.until.as_str()), ("Medium", "月に1回も起きない", A, "2999-12-31"));
    assert!(!r.at.is_empty());
    assert_has(&c.0.read(RISKS), &["sdh/risks@1"], &[]);
    assert!(c.is_valid("field"));
}

#[test]
fn ac_0xayh0kw_02_accept() {
    let c = project();
    save(&c, vec![risk("c", "p", "Low", "2999-12-31")]);
    let mut args = risk_args("c", "p", "High", "b");
    args.push("-y");
    assert_eq!(accept(&c, &args, "").code, 0);
    let risks = saved(&c);
    assert_eq!(risks.len(), 1);
    assert_eq!((risks[0].level.as_str(), risks[0].reason.as_str(), risks[0].until.as_str()), ("High", "b", ""));
}

#[test]
fn ac_0xayh0kw_03_accept() {
    let c = project();
    let cases: [&[&str]; 7] = [
        &["--risk", "c", "--at", "p", "--level", "Low"],
        &["--risk", "c", "--level", "Low", "--reason", "r"],
        &["--risk", "c", "--at", "p", "--reason", "r"],
        &["--risk", "c", "--at", "p", "--level", "Big", "--reason", "r"],
        &["--risk", "c", "--at", "p", "--level", "Low", "--reason", "r", "--until", "2000-01-01"],
        &["--risk", "c", "--at", "p", "--level", "Low", "--reason", "r", "--until", "tomorrow"],
        &["--risk", "c", "--at", "p", "--level", "Low", "--reason", "r", "--until", "2999-02-30"],
    ];
    for args in cases {
        let output = accept(&c, args, "y\n");
        assert_eq!(output.code, 2);
        if args.contains(&"Big") {
            assert_has(&output.stderr, &["Critical・High・Medium・Low・None"], &[]);
        }
    }
    assert!(!c.exists(RISKS));
}

#[test]
fn ac_0xayh0kw_04_accept() {
    let c = project();
    let args = risk_args("c", "p", "Low", "r");
    let no = accept(&c, &args, "n\n");
    assert_eq!(no.code, 1);
    assert_has(&format!("{}{}", no.stdout, no.stderr), &["やめました"], &[]);
    let piped = without_terminal(&c, &args);
    assert_eq!(piped.code, 2);
    assert_has(&piped.stderr, &[NOT_HUMAN], &[]);
    assert!(!c.exists(RISKS));
}

#[test]
fn ac_0xayh0kw_05_list() {
    let c = project();
    let day = chrono::NaiveDate::parse_from_str(&today(), "%Y-%m-%d").unwrap();
    let yesterday = day.pred_opt().unwrap().to_string();
    save(&c, vec![risk("いつまでも", "p1", "Low", ""), risk("昨日まで", "p2", "High", &yesterday)]);
    let before = c.0.read(RISKS);
    let output = without_terminal(&c, &["--list"]);
    assert_eq!(output.code, 0);
    assert_has(&output.stdout, &["いつまでも", "昨日まで", "p1", "p2", "[Low]", "[High]", "理由", A, &ago(1)], &[]);
    assert_eq!(output.stdout.matches("期限切れ").count(), 1);
    assert_eq!(c.0.read(RISKS), before);
}

#[test]
fn ac_0xayh0kw_06_list() {
    let output = accept(&project(), &["--list"], "");
    assert_eq!(output.code, 0);
    assert_has(&output.stdout, &["容認したリスクはありません"], &[]);
}

#[test]
fn ac_0xayh0kw_07_remove() {
    let c = project();
    save(&c, vec![risk("1件目", "p", "Low", ""), risk("2件目", "p", "Low", "")]);
    assert_eq!(accept(&c, &["--remove", "--risk", "1件目", "--at", "p", "-y"], "").code, 0);
    let left: Vec<String> = saved(&c).into_iter().map(|r| r.content).collect();
    assert_eq!(left, ["2件目"]);
    // 改行を含む内容は、一覧に出る 1 行の形で指定できる
    save(&c, vec![risk("上\n下", "p", "Low", "")]);
    assert_eq!(accept(&c, &["--remove", "--risk", "上 下", "--at", "p", "-y"], "").code, 0);
    assert_eq!(saved(&c).len(), 0);
}

#[test]
fn ac_0xayh0kw_08_remove() {
    let c = project();
    save(&c, vec![risk("内容", "p", "Low", "")]);
    let before = c.0.read(RISKS);
    assert_eq!(accept(&c, &["--remove", "--risk", "内客", "--at", "p"], "y\n").code, 1);
    assert_eq!(accept(&c, &["--remove", "--risk", "内容", "--at", "p"], "n\n").code, 1);
    assert_eq!(without_terminal(&c, &["--remove", "--risk", "内容", "--at", "p", "-y"]).code, 2);
    assert_eq!(c.0.read(RISKS), before);
}

#[test]
fn ac_0xayh0kw_09_remaining() {
    let c = acceptable(&[awaiting(S1, A)]);
    let findings = [
        finding("対処で直さない高", "High", "declined"),
        finding("未対処の中", "Medium", "open"),
        finding("低いもの", "Low", "declined"),
        finding("誤検知", "High", "false_positive"),
        "{ summary: レベルなし, resolution: declined, reason: r }".to_string(),
    ];
    review(&c, "model", &ago(10), &findings.each_ref().map(String::as_str));
    panel(&c, "feature", &ago(9));
    let output = complete(&c, &[], "n\n").stdout;
    assert_has(
        &output,
        &[
            "[High] 対処で直さない高",
            "[Medium] 未対処の中",
            "[Medium] 休日を数えない",
            "[Medium] 返却日が空の場合が無い",
            "位置: model",
            "位置: feature",
            &ago(10),
            &ago(9),
            "2 件あります",
        ],
        &["低いもの", "誤検知", "レベルなし", "表の順"],
    );
    // 残ったリスクは、承諾するかを聞く前に出る
    assert!(output.find("休日を数えない") < output.rfind("か？"));
}

#[test]
fn ac_0xayh0kw_10_remaining() {
    let c = acceptable(&[marked(S1, A, 25), awaiting(S1, A)]);
    review(&c, "strategy", &ago(30), &[&finding("前の作業の指摘", "High", "declined")]);
    review(&c, "model", &ago(22), &[&finding("1回目と2回目の間", "High", "declined")]);
    assert_has(&complete(&c, &[], "n\n").stdout, &["1回目と2回目の間"], &["前の作業の指摘"]);
}

#[test]
fn ac_0xayh0kw_11_remaining() {
    let c = acceptable(&[awaiting(S1, A)]);
    review(&c, "model", &ago(10), &[&finding("容認する中", "Medium", "declined")]);
    save(&c, vec![risk("容認する中", "model", "Medium", ""), risk("昨日まで", "p", "Low", "2000-01-01")]);
    let output = complete(&c, &["-y"], "");
    assert_eq!(output.code, 0);
    assert_has(&output.stdout, &["容認済みのリスク", "容認する中", "昨日まで", "期限切れ"], &["残っているリスク"]);
    assert_eq!(output.stdout.matches("期限切れ").count(), 1);
}

#[test]
fn ac_0xayh0kw_12_remaining() {
    let c = acceptable(&[started(marked(S1, A, 20), 3)]);
    review(&c, "model", &ago(10), &[&finding("重大なもの", "Critical", "declined")]);
    let output = complete(&c, &["-y"], "");
    assert_eq!(output.code, 0);
    assert_has(&output.stdout, &["[Critical] 重大なもの"], &[]);
}

fn accepts(records: &RiskRecords, content: &str, position: &str, level: FindingLevel, day: &str) -> bool {
    let got = records.accepts(content, position, level, day);
    println!("実際: {content} {position} {} {day} は容認済み={got}", level.name());
    got
}

#[test]
fn ac_0xayh0kw_13_match() {
    let mut records = RiskRecords::default();
    records.replace(vec![risk("c", "p", "Medium", "")]);
    let day = today();
    for (level, want) in [(FindingLevel::Low, true), (FindingLevel::Medium, true), (FindingLevel::High, false)] {
        assert_eq!(accepts(&records, "c", "p", level, &day), want);
    }
    assert!(!accepts(&records, "d", "p", FindingLevel::Medium, &day));
    assert!(!accepts(&records, "c", "q", FindingLevel::Medium, &day));
}

#[test]
fn ac_0xayh0kw_14_match() {
    let mut records = RiskRecords::default();
    records.replace(vec![risk("c", "p", "Medium", "2026-12-20")]);
    assert!(accepts(&records, "c", "p", FindingLevel::Medium, "2026-12-20"));
    assert!(!accepts(&records, "c", "p", FindingLevel::Medium, "2026-12-21"));
}

#[test]
fn ac_0xayh0kw_15_guard() {
    let c = project();
    let path = c.0.join(RISKS);
    let is_denied = |tool: super::feat_0017_gate::project::Tool| denied(&tool.before(&c.0, &Confirmed::default())).is_some();
    assert!(is_denied(write_to(path.to_str().unwrap())));
    assert!(is_denied(bash("echo x >> spec/risks.yaml")));
    assert!(is_denied(bash("sdh accept --list")));
    assert!(is_denied(bash("sdh accept --risk c --at p --level Low --reason r")));
    assert!(!is_denied(bash("sdh accept --help")));
}

#[test]
fn ac_0xayh0kw_16_accept() {
    let c = project();
    let day = today();
    let mut args = risk_args("c", "p", "Low", "r");
    args.extend(["--until", &day, "-y"]);
    assert_eq!(accept(&c, &args, "").code, 0);
    assert_eq!(saved(&c)[0].until, day);
}

/// 任せる前の strategy の High と、任せた後の model の Medium の指摘を持つ案件。
fn with_two_findings(c: &Confirming) {
    review(c, "strategy", &ago(30), &[&finding("前の高", "High", "declined")]);
    review(c, "model", &ago(10), &[&finding("後の中", "Medium", "declined")]);
}

#[test]
fn ac_0xayh0kw_17_status() {
    let alone = project();
    with_two_findings(&alone);
    let text = status(&alone);
    assert_has(&text, &["[High] 前の高", "[Medium] 後の中", "位置: strategy", "位置: model", &ago(30), &ago(10), "sdh accept --risk"], &[]);

    let c = acceptable(&[awaiting(S1, A)]);
    with_two_findings(&c);
    assert_has(&status(&c), &["[Medium] 後の中", "sdh accept --risk"], &["前の高"]);
    assert_eq!(complete(&c, &["-y"], "").code, 0);
    assert_has(&status(&c), &["[High] 前の高", "[Medium] 後の中"], &[]);
    let mut args = risk_args("前の高", "strategy", "High", "r");
    args.push("-y");
    assert_eq!(accept(&c, &args, "").code, 0);
    assert_has(&status(&c), &["[Medium] 後の中"], &["前の高"]);
}

#[test]
fn ac_0xayh0kw_18_unreadable() {
    let c = acceptable(&[awaiting(S1, A)]);
    review(&c, "model", &ago(10), &[&finding("残る中", "Medium", "declined")]);
    let broken = "<<<<<<< HEAD\nrisks: []\n=======\nrisks: []\n>>>>>>> b\n";
    c.0.write(RISKS, broken);
    let mut add = risk_args("c", "p", "Low", "r");
    add.push("-y");
    for args in [add, vec!["--remove", "--risk", "c", "--at", "p", "-y"], vec!["--list"]] {
        let output = accept(&c, &args, "");
        assert_eq!(output.code, 2);
        assert_has(&output.stderr, &[RISKS], &[]);
    }
    assert_eq!(c.0.read(RISKS), broken);
    for text in [status(&c), complete(&c, &[], "n\n").stdout] {
        assert_has(&text, &["記録を読めない", "[Medium] 残る中"], &[]);
    }
}
