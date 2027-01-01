//! FEAT-0X9RWDCN-PRINCIPLE：要望に共通する原則の確定と確認。

use chrono::{Duration, SecondsFormat, Utc};

use sdh::confirmation::domain::delegation::Delegation;

use super::support::confirming::*;
use super::support::merging;
use super::support::spec_project::SpecProject;
use super::feat_0017_gate::project::{denied, write_to};
use super::support::{Output, enter, repo_file, run_sdh};

const PRINCIPLES: &str = "spec/principles.yaml";
const DELEGATIONS: &str = "spec/delegations.yaml";
const RECORD: &str = "spec/examinations/principles.yaml";
const EARLIER: [&str; 4] = ["field", "strategy", "model", "feature"];
const ALL_DONE: &str = "すべての工程が確認済みです";
const TOUCHES: &str = "touches: { elements: [Loan] }\n";
const KEEP: &str = "利用者のデータは、確認なしに削除しない";

/// 原則 1 つの YAML。doubts は YAML の 1 行の一覧。
fn entry(id: &str, statement: &str, doubts: &str) -> String {
    format!("  - id: {id}\n    statement: {statement}\n    rationale: 削除したデータは復元できない\n    stories: [STORY-0001]\n    doubts: {doubts}\n")
}

fn principles(entries: &[String]) -> String {
    if entries.is_empty() {
        return "format: sdh/principles@1\nprinciples: []\n".to_string();
    }
    format!("format: sdh/principles@1\nprinciples:\n{}", entries.concat())
}

fn a() -> String {
    entry("PRN-0001-KEEP", KEEP, "[]")
}

fn b() -> String {
    entry("PRN-0002-STOP", "停止するときは通知する", "[通知の相手が決まっていない]")
}

/// 要求が referenced の原則を参照する、エラーの無い案件。
fn referring(referenced: &str) -> SpecProject {
    if referenced.is_empty() {
        return full_project();
    }
    full_project().replacing(FEATURE, TOUCHES, &format!("{TOUCHES}    principles: [{referenced}]\n"))
}

fn project(referenced: &str, declared: &[String]) -> SpecProject {
    referring(referenced).with(PRINCIPLES, &principles(declared))
}

fn examine(c: &Confirming, answer: &str) -> Output {
    c.run(AUTHOR, &["examine", "principles"], answer)
}

/// 原則を審査して記録する。
fn examined(c: &Confirming) -> &Confirming {
    let output = examine(c, "y\n");
    println!("実際: examine={}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    c
}

fn command(c: &Confirming, who: &str, args: &[&str]) -> Output {
    c.0.git(&["config", "user.email", who]);
    let root = c.0.path().to_str().unwrap().to_string();
    let output = enter(&[args, &["--root", &root]].concat(), "");
    println!("実際: sdh {args:?}={}\n{}{}", output.code, output.stdout, output.stderr);
    output
}

fn status(c: &Confirming) -> String {
    let output = command(c, AUTHOR, &["status"]);
    assert_eq!(output.code, 0);
    output.stdout
}

/// 「次にすること」の行。
fn next_of(status: &str) -> &str {
    status.lines().find(|line| line.starts_with("次にすること：")).unwrap()
}

fn line_of<'a>(status: &'a str, name: &str) -> &'a str {
    status.lines().find(|line| line.starts_with(&format!("{name} "))).unwrap_or("")
}

/// すべての工程を確認した案件にする。
fn verified(c: &Confirming) -> &Confirming {
    c.confirmed(&EARLIER).receipt(&[("0001-01", "pass")], false);
    assert_eq!(c.reviewed("verify", "").code, 0);
    c.signed(own_kind("verify"), "verify", APPROVER, "2026-01-01T05:00:00Z");
    c
}

fn ago(days: i64) -> String {
    (Utc::now() - Duration::days(days)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// AUTHOR の承諾待ちの委任を置いてコミットする。
fn delegated(c: &Confirming) -> &Confirming {
    let delegation = Delegation::new("STORY-0001", false, AUTHOR, &ago(20)).until_completed();
    merging::write_delegations(&c.0, &[Delegation { confirmed_at: ago(3), ..delegation }]);
    c.commit_as(AUTHOR);
    c
}

fn complete(c: &Confirming) -> Output {
    let output = c.run(AUTHOR, &["complete"], "y\n");
    println!("実際: complete={}\n{}{}", output.code, output.stdout, output.stderr);
    output
}

/// sdh check の出力。
fn check(c: &Confirming) -> Output {
    command(c, AUTHOR, &["check"])
}

/// AC-0X9RWDCN-01-SHAPE
#[test]
fn ac_0x9rwdcn_01_valid_principle() {
    let found = project("PRN-0001-KEEP", &[a()]).found();
    assert!(found.is_empty(), "{found:?}");
}

/// AC-0X9RWDCN-02-SHAPE-ERRORS
#[test]
fn ac_0x9rwdcn_02_shape_errors() {
    let cases = [
        (principles(&[a()]).replace("    doubts: []\n", ""), "SPEC-SCHEMA"),
        (principles(&[a()]).replace("    rationale: 削除したデータは復元できない\n", ""), "SPEC-RATIONALE"),
        (principles(&[a()]).replace("[STORY-0001]", "[]"), "SPEC-SCHEMA"),
        (principles(&[a()]).replace("STORY-0001", "STORY-0009"), "SPEC-ID"),
        (principles(&[a(), entry("PRN-0001-OTHER", "別の文", "[]")]), "SPEC-ID"),
        (principles(&[a()]).replace("sdh/principles@1", "sdh/principles@2"), "SPEC-SCHEMA"),
    ];
    for (content, law) in cases {
        let c = Confirming::new(&referring("").with(PRINCIPLES, &content));
        let output = check(&c);
        assert_eq!(output.code, 1, "{content}");
        assert!(output.stdout.contains(law), "{law}: {content}");
    }
}

/// AC-0X9RWDCN-03-NO-FILE
#[test]
fn ac_0x9rwdcn_03_no_file_no_record() {
    let c = Confirming::new(&referring(""));
    verified(&c);
    delegated(&c);
    for text in [check(&c).stdout, status(&c), complete(&c).stdout] {
        assert!(!text.contains("原則") && !text.contains("principles") && !text.contains("PRINCIPLE"), "{text}");
    }
}

/// AC-0X9RWDCN-04-REFERENCE
#[test]
fn ac_0x9rwdcn_04_requirement_reference() {
    let unknown = project("PRN-0009-KEEP", &[a()]).found();
    assert!(unknown.iter().any(|l| l.starts_with("SPEC-ID spec/features/FEAT-0001.yaml") && l.contains("PRN-0009-KEEP")), "{unknown:?}");
    for written in ["PRN-0001", "PRN-0001-OTHER"] {
        let found = project(written, &[a()]).found();
        assert!(found.is_empty(), "{written}: {found:?}");
    }
}

/// AC-0X9RWDCN-05-UNCHECKED
#[test]
fn ac_0x9rwdcn_05_unchecked_warning() {
    let c_principle = entry("PRN-0003-LOG", "操作は記録する", "[]");
    let spec = project("PRN-0003-LOG", &[a(), b(), c_principle.clone()]).replacing(
        FEATURE,
        "acceptance:\n",
        "  - id: REQ-0001-02\n    ears: e\n    rationale: r\n    principles: [PRN-0002-STOP]\nacceptance:\n",
    );
    // 法則の選択に PRINCIPLE-UNCHECKED が無くても、警告は出る
    let spec = spec.replacing("spec/field.yaml", "laws: [builtin/*, project/*]", "laws: [project/*]");
    let c = Confirming::new(&spec);
    examined(&c);
    c.0.write(PRINCIPLES, principles(&[a(), b(), c_principle, entry("PRN-0004-NEW", "新しい文", "[]")]));
    let output = check(&c);
    assert_eq!(output.code, 0);
    let warned: Vec<&str> = output.stdout.lines().filter(|l| l.contains("を、受入基準を持つ要求が 1 件も参照していません")).collect();
    println!("実際: 警告={warned:#?}");
    assert_eq!(warned.len(), 2);
    assert!(warned[0].contains("PRN-0001-KEEP") && warned[1].contains("PRN-0002-STOP"), "{warned:?}");
}

/// 原則 A と B を書いて審査した案件。
fn confirmed_pair() -> Confirming {
    let c = Confirming::new(&project("PRN-0001-KEEP", &[a(), b()]));
    examined(&c);
    c
}

fn standing(c: &Confirming) -> String {
    let shown = status(c);
    line_of(&shown, "principles").to_string()
}

/// AC-0X9RWDCN-06-CONFIRM
#[test]
fn ac_0x9rwdcn_06_examine() {
    let c = Confirming::new(&project("", &[a(), b()]));
    let no = examine(&c, "n\n");
    println!("実際: n={}\n{}", no.code, no.stdout);
    assert_eq!(no.code, 1);
    assert!(!c.exists(RECORD));
    let yes = examine(&c, "y\n");
    println!("実際: y={}\n{}", yes.code, yes.stdout);
    assert_eq!(yes.code, 0);
    for shown in [&no.stdout, &yes.stdout] {
        for want in [KEEP, "停止するときは通知する", "削除したデータは復元できない", "通知の相手が決まっていない", "なし"] {
            assert!(shown.contains(want), "{want}");
        }
    }
    let record = c.0.read(RECORD);
    println!("実際: 記録\n{record}");
    for want in ["spec/principles.yaml#PRN-0001-KEEP", "spec/principles.yaml#PRN-0002-STOP", "sha256:"] {
        assert!(record.contains(want), "{want}");
    }
    let line = standing(&c);
    assert!(line.contains("有効"), "{line}");
    let again = examine(&c, "y\n");
    println!("実際: もう一度={} {}{}", again.code, again.stdout, again.stderr);
    assert_eq!(again.code, 1);
}

/// AC-0X9RWDCN-07-REVISED
#[test]
fn ac_0x9rwdcn_07_revised() {
    let c = confirmed_pair();
    c.0.write(PRINCIPLES, principles(&[entry("PRN-0001-KEEP", "直した後の文", "[]")]));
    let output = examine(&c, "y\n");
    println!("実際: {}\n{}", output.code, output.stdout);
    assert_eq!(output.code, 0);
    assert!(output.stdout.contains("直した後の文"));
    let deleted = output.stdout.split("削除した原則").nth(1).unwrap_or("");
    assert!(deleted.contains("PRN-0002-STOP"), "{deleted}");
    let record = c.0.read(RECORD);
    println!("実際: 記録\n{record}");
    assert!(record.contains("#PRN-0001-KEEP") && !record.contains("PRN-0002"));
}

/// AC-0X9RWDCN-08-WHITESPACE
#[test]
fn ac_0x9rwdcn_08_unchanged_meaning() {
    let c = confirmed_pair();
    let changed = principles(&[a(), b()])
        .replacen(&format!("statement: {KEEP}"), &format!("statement: \"  {KEEP}  \""), 1)
        .replace("rationale: 削除したデータは復元できない", "rationale: 理由を直した")
        .replace("[通知の相手が決まっていない]", "[]");
    c.0.write(PRINCIPLES, changed);
    let line = standing(&c);
    println!("実際: {line}");
    assert!(line.contains("有効"));
}

/// AC-0X9RWDCN-09-EMPTY
#[test]
fn ac_0x9rwdcn_09_delete_all() {
    let c = Confirming::new(&project("", &[a()]));
    examined(&c);
    std::fs::remove_file(c.0.join(PRINCIPLES)).unwrap();
    let output = examine(&c, "y\n");
    println!("実際: {}\n{}", output.code, output.stdout);
    assert_eq!(output.code, 0);
    assert!(output.stdout.contains("PRN-0001-KEEP"));
    let record = c.0.read(RECORD);
    println!("実際: 記録\n{record}");
    assert!(!record.contains("PRN-"));
}

/// AC-0X9RWDCN-10-BROKEN と AC-0X9RWDCN-24-ERROR
fn refused_to_record(content: &str) {
    let c = Confirming::new(&referring("").with(PRINCIPLES, content));
    let output = examine(&c, "y\n");
    println!("実際: {}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 1, "{content}");
    assert!(format!("{}{}", output.stdout, output.stderr).contains("principles.yaml"));
    assert!(!c.exists(RECORD));
}

/// AC-0X9RWDCN-10-BROKEN
#[test]
fn ac_0x9rwdcn_10_unreadable() {
    refused_to_record("principles: [\n");
}

/// AC-0X9RWDCN-24-ERROR
#[test]
fn ac_0x9rwdcn_24_shape_error() {
    refused_to_record(&principles(&[a()]).replace("    doubts: []\n", ""));
    refused_to_record(&principles(&[a(), entry("PRN-0001-OTHER", "別の文", "[]")]));
}

/// AC-0X9RWDCN-11-UNDO
#[test]
fn ac_0x9rwdcn_11_undo() {
    let c = Confirming::new(&project("", &[a()]));
    examined(&c);
    c.commit_as(AUTHOR);
    let first = c.0.read(RECORD);
    c.0.write(PRINCIPLES, principles(&[a(), b()]));
    examined(&c);
    c.commit_as(AUTHOR);
    let output = c.run(AUTHOR, &["undo"], "y\n");
    println!("実際: undo={}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    assert_eq!(c.0.read(RECORD), first);
    let line = standing(&c);
    assert!(line.contains("失効"), "{line}");
}

/// AC-0X9RWDCN-12-MERGE
#[test]
fn ac_0x9rwdcn_12_merge_revised() {
    let c = Confirming::new(&project("", &[]));
    verified(&c);
    delegated(&c);
    c.0.write(PRINCIPLES, principles(&[a()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["branch", "other"]);
    let revised = entry("PRN-0001-KEEP", "直した文", "[]");
    c.0.write(PRINCIPLES, principles(&[revised]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "other"]);
    c.0.write(PRINCIPLES, principles(&[a(), b()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "main"]);
    // 自分の側（main）が文を直し、相手の側は分かれる前のままの項目を持つ
    merging::start_merge(&c.0);
    c.0.write(PRINCIPLES, principles(&[a(), b()]));
    let output = c.0.sdh(&["merge-records"]);
    println!("実際: merge-records={}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    let record = c.0.read(RECORD);
    println!("実際: 記録\n{record}");
    assert!(record.contains("unconfirmed"));
    c.commit_as(AUTHOR);
    let refused = complete(&c);
    assert_eq!(refused.code, 1);
    assert!(refused.stdout.contains("sdh examine principles"));
}

/// AC-0X9RWDCN-12-MERGE
#[test]
fn ac_0x9rwdcn_12_merge_renamed() {
    let c = Confirming::new(&project("", &[]));
    verified(&c);
    delegated(&c);
    c.0.write(PRINCIPLES, principles(&[a()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["branch", "other"]);
    let renamed = entry("PRN-0001-RENAMED", KEEP, "[]");
    let added = entry("PRN-0003-ADDED", "追加した原則", "[]");
    c.0.write(PRINCIPLES, principles(&[renamed.clone(), added.clone()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "other"]);
    c.0.write(PRINCIPLES, principles(&[a(), b()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "main"]);
    // 自分の側がキーワードだけを変えた原則は、候補にしない
    merging::start_merge(&c.0);
    c.0.write(PRINCIPLES, principles(&[renamed, b(), added]));
    let output = c.0.sdh(&["merge-records"]);
    println!("実際: merge-records={}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    let record = c.0.read(RECORD);
    println!("実際: 記録\n{record}");
    // 追加した原則だけが未確定になる
    assert_eq!(record.matches("unconfirmed").count(), 1);
}

/// AC-0X9RWDCN-12-MERGE
#[test]
fn ac_0x9rwdcn_12_merge() {
    let c = Confirming::new(&project("", &[]));
    verified(&c);
    delegated(&c);
    c.0.git(&["branch", "other"]);
    c.0.write(PRINCIPLES, principles(&[a()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "other"]);
    c.0.write(PRINCIPLES, principles(&[b()]));
    examined(&c);
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "main"]);
    merging::start_merge(&c.0);
    c.0.write(PRINCIPLES, principles(&[a(), b()]));
    let output = c.0.sdh(&["merge-records"]);
    println!("実際: merge-records={}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    let record = c.0.read(RECORD);
    println!("実際: 記録\n{record}");
    // 相手の側の記録に無い原則は、未確定の項目として残る
    assert!(record.contains("PRN-0001") && record.contains("unconfirmed"));
    c.commit_as(AUTHOR);
    let refused = complete(&c);
    assert_eq!(refused.code, 1);
    assert!(refused.stdout.contains("sdh examine principles"));
    // 衝突を直すときに、自分の側で確定した原則を消しても、審査なしでは無くならない
    c.0.write(PRINCIPLES, principles(&[b()]));
    assert_eq!(complete(&c).code, 1);
}

/// AC-0X9RWDCN-13-REFUSE
#[test]
fn ac_0x9rwdcn_13_human_examination_only() {
    let c = Confirming::new(&project("", &[a()]));
    delegated(&c);
    let approve = c.run(AUTHOR, &["approve", "principles"], "y\n");
    let panel = c.panel("principles", &votes(5));
    for output in [approve, panel] {
        let shown = format!("{}{}", output.stdout, output.stderr);
        println!("実際: {}\n{shown}", output.code);
        assert_ne!(output.code, 0);
        assert!(shown.contains("審査で確定します（sdh examine principles）"));
    }
    let output = c.run_where(AUTHOR, &["examine", "principles"], "y\n", &|| Err("人の端末ではありません".to_string()));
    println!("実際: {} {}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 2);
    for dir in [RECORD, "spec/approvals/principles.yaml", "spec/panels/principles.yaml"] {
        assert!(!c.exists(dir), "{dir}");
    }
}

/// 原則の確認の記録を、手で置く。
fn hand_record(c: &Confirming, dir: &str, extra: &str) {
    let record = c.0.read(RECORD).replace("by: ", &format!("{extra}by: "));
    std::fs::remove_file(c.0.join(RECORD)).unwrap();
    c.0.write(&format!("spec/{dir}/principles.yaml"), record);
}

/// AC-0X9RWDCN-14-CI
#[test]
fn ac_0x9rwdcn_14_ci() {
    for (dir, want_code) in [("approvals", 1), ("panels", 1), ("examinations", 0)] {
        let c = Confirming::new(&project("", &[a()]));
        let base = c.0.git(&["rev-parse", "HEAD"]);
        examined(&c);
        if dir != "examinations" {
            hand_record(&c, dir, "");
        }
        c.commit_as(AUTHOR);
        let output = run_sdh(c.0.path(), &["ci", "signoffs", "--base", &base], &[("GITHUB_ACTIONS", ""), ("GITHUB_EVENT_PATH", "")]);
        println!("実際: {dir}: ci={}\n{}{}", output.code, output.stdout, output.stderr);
        assert_eq!(output.code, want_code, "{dir}");
        if want_code == 1 {
            assert!(output.stdout.contains(&format!("spec/{dir}/principles.yaml")));
        }
    }
}

/// AC-0X9RWDCN-14-CI
#[test]
fn ac_0x9rwdcn_14_keyword_renamed() {
    let c = Confirming::new(&project("", &[a()]));
    let base = c.0.git(&["rev-parse", "HEAD"]);
    examined(&c);
    c.0.write(PRINCIPLES, principles(&[entry("PRN-0001-HOLD", KEEP, "[]")]));
    c.commit_as(AUTHOR);
    let output = run_sdh(c.0.path(), &["ci", "signoffs", "--base", &base], &[("GITHUB_ACTIONS", ""), ("GITHUB_EVENT_PATH", "")]);
    println!("実際: ci={}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
}

/// 承諾できる作業のある案件で、原則の状態を prepare で作る。
fn awaiting_work(referenced: &str, declared: &[String], prepare: impl Fn(&Confirming)) -> Confirming {
    let c = Confirming::new(&project(referenced, declared));
    prepare(&c);
    verified(&c);
    delegated(&c);
    c
}

/// status が完了も人の承諾も出さず、complete が委任の記録を変えずに拒否することを確かめる。次にすることの行を返す。
fn blocked_completion(c: &Confirming) -> String {
    let shown = status(c);
    let next = next_of(&shown).to_string();
    assert!(!next.contains(ALL_DONE) && !next.contains("人の承諾"), "{next}");
    let before = c.0.read(DELEGATIONS);
    let output = complete(c);
    assert_eq!(output.code, 1);
    let shown = format!("{}{}", output.stdout, output.stderr);
    assert!(shown.contains("原則") || shown.contains(PRINCIPLES), "{shown}");
    assert_eq!(c.0.read(DELEGATIONS), before);
    next
}

/// AC-0X9RWDCN-15-CANDIDATE
#[test]
fn ac_0x9rwdcn_15_block() {
    let candidate = awaiting_work("", &[a()], |_| {});
    assert!(blocked_completion(&candidate).contains("sdh examine principles"));
    let deleted = awaiting_work("", &[a()], |c| {
        examined(c);
        c.0.write(PRINCIPLES, principles(&[]));
    });
    assert!(blocked_completion(&deleted).contains("sdh examine principles"));
    let unreferenced = awaiting_work("", &[a()], |c| {
        examined(c);
        c.0.write(
            "spec/acceptances.yaml",
            "format: sdh/acceptances@1\nacceptances:\n  - { law: PRINCIPLE-UNCHECKED, trace: \"spec/principles.yaml:3\", message: 原則 PRN-0001-KEEP を、受入基準を持つ要求が 1 件も参照していません, reason: r, bundle: verify, by: h@x, at: \"2026-01-01T00:00:00Z\" }\n",
        );
        let output = check(c);
        assert!(!output.stdout.contains("[警告] PRINCIPLE-UNCHECKED"), "受容できていない");
    });
    // 記録を読めないか、人の審査の記録でなければ、原則を削除しても止まる
    for replaced in ["<<<<<<< HEAD\n", "via: delegation\n"] {
        let c = awaiting_work("", &[a()], |c| {
            examined(c);
            let record = c.0.read(RECORD).replace("by: ", &format!("{replaced}by: "));
            c.0.write(RECORD, record);
            c.0.write(PRINCIPLES, principles(&[]));
        });
        assert!(blocked_completion(&c).contains("sdh examine principles"), "{replaced}");
        examined(&c);
        assert!(standing(&c).contains("有効"), "{replaced}");
    }
    let next = blocked_completion(&unreferenced);
    assert!(next.contains("要求（principles）と受入基準を追加する"), "{next}");
}

/// AC-0X9RWDCN-16-STALE
#[test]
fn ac_0x9rwdcn_16_stale() {
    let revised = [entry("PRN-0001-KEEP", "直した文", "[]")];
    // 実装と検証の作業
    let c = awaiting_work("PRN-0001-KEEP", &[a()], |c| {
        examined(c);
    });
    c.0.write(PRINCIPLES, principles(&revised));
    examined(&c);
    refused_as_stale(&c);
    // 変更要求の作業。機能仕様のファイルを変えた場合を含む
    for is_feature_changed in [false, true] {
        let spec = project("PRN-0001-KEEP", &[a()])
            .with("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nstory: STORY-0001\nsources: [OBS-0001]\nkind: modify\naffects: [Loan]\nrationale: r\n");
        let c = Confirming::new(&spec);
        examined(&c);
        verified(&c);
        let delegation = Delegation::new("STORY-0001", false, AUTHOR, &ago(20)).until_completed();
        merging::write_delegations(&c.0, &[Delegation { confirmed_at: ago(3), cycle: "change".into(), ..delegation }]);
        c.signed(own_kind("change:"), "change:CHG-0001", APPROVER, &ago(3));
        c.commit_as(AUTHOR);
        c.0.write(PRINCIPLES, principles(&revised));
        examined(&c);
        if is_feature_changed {
            c.0.write(FEATURE, c.0.read(FEATURE) + "# 変更\n");
        }
        refused_as_stale(&c);
    }
}

fn refused_as_stale(c: &Confirming) {
    let shown = status(c);
    let next = next_of(&shown);
    assert!(!next.contains(ALL_DONE) && !next.contains("人の承諾"), "{next}");
    assert!(next.contains("機能仕様") || next.contains("検証") || next.contains("feature") || next.contains("verify"), "{next}");
    let output = complete(c);
    assert_eq!(output.code, 1);
    let shown = format!("{}{}", output.stdout, output.stderr);
    assert!(shown.contains("原則") && shown.contains("失効"), "{shown}");
}

/// AC-0X9RWDCN-16-STALE
#[test]
fn ac_0x9rwdcn_16_reference_removed() {
    let c = awaiting_work("PRN-0001-KEEP", &[a()], |c| {
        examined(c);
    });
    c.0.write(FEATURE, c.0.read(FEATURE).replace("    principles: [PRN-0001-KEEP]\n", ""));
    let output = complete(&c);
    let shown = format!("{}{}", output.stdout, output.stderr);
    assert_eq!(output.code, 1);
    assert!(!shown.contains("原則を直したか削除した"), "{shown}");
}

/// AC-0X9RWDCN-17-BROKEN
#[test]
fn ac_0x9rwdcn_17_unreadable() {
    for (referenced, has_record) in [("", true), ("", false), ("PRN-0001-KEEP", true)] {
        let c = awaiting_work(referenced, &[a()], |c| {
            if has_record {
                examined(c);
            }
        });
        c.0.write(PRINCIPLES, "principles: [\n");
        let next = blocked_completion(&c);
        assert!(next.contains("spec/principles.yaml を直す"), "{referenced} {has_record}: {next}");
    }
}

/// AC-0X9RWDCN-29-SCHEMA-ERROR
#[test]
fn ac_0x9rwdcn_29_schema_error() {
    let broken = [principles(&[a()]).replace("    doubts: []\n", ""), principles(&[a(), entry("PRN-0001-OTHER", "別の文", "[]")])];
    for content in broken {
        let c = awaiting_work("PRN-0001-KEEP", &[a()], |c| {
            examined(c);
        });
        c.0.write(PRINCIPLES, &content);
        let next = blocked_completion(&c);
        assert!(next.contains("spec/principles.yaml を直す"), "{next}");
    }
}

/// AC-0X9RWDCN-18-PROCEED
#[test]
fn ac_0x9rwdcn_18_panel_proceeds() {
    let c = Confirming::new(&project("", &[a()]));
    c.confirmed(&["field", "strategy", "model"]);
    delegated(&c);
    assert_eq!(c.reviewed("feature", "").code, 0);
    let output = c.panel("feature", &c.votes("feature", 3));
    println!("実際: {}\n{}{}", output.code, output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    assert!(c.exists("spec/panels/feature.yaml") && c.exists("spec/approvals/feature.yaml"));
}

/// 要求が A だけを参照し、B は参照されない、全部の確認が有効な案件。
fn all_confirmed() -> Confirming {
    let spec = project("PRN-0001-KEEP", &[a(), b()])
        .with("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [OBS-0001]\nkind: modify\naffects: [Loan]\nrationale: r\n");
    let c = Confirming::new(&spec);
    examined(&c);
    verified(&c);
    c.signed(own_kind("change:"), "change:CHG-0001", APPROVER, "2026-01-01T06:00:00Z");
    c
}

const BUNDLES: [&str; 6] = ["field", "strategy", "model", "change:CHG-0001", "feature", "verify"];

fn stale_bundles(c: &Confirming) -> Vec<&'static str> {
    let stale: Vec<&str> = BUNDLES.into_iter().filter(|name| !c.is_valid(name)).collect();
    println!("実際: 失効={stale:?}");
    stale
}

/// AC-0X9RWDCN-19-RELATED
#[test]
fn ac_0x9rwdcn_19_only_related() {
    let revised_a = entry("PRN-0001-KEEP", "直した文", "[]");
    let cases: [(Vec<String>, Vec<&str>); 4] = [
        (vec![revised_a, b()], vec!["feature", "verify"]),
        (vec![b()], vec!["feature", "verify"]),
        (vec![a(), entry("PRN-0002-STOP", "直した文", "[通知の相手が決まっていない]")], vec![]),
        (vec![a().replace("削除したデータは復元できない", "別の理由").replace("doubts: []", "doubts: [迷い]"), b()], vec![]),
    ];
    for (declared, want) in cases {
        let c = all_confirmed();
        assert_eq!(stale_bundles(&c), Vec::<&str>::new());
        c.0.write(PRINCIPLES, principles(&declared));
        assert_eq!(stale_bundles(&c), want, "{declared:?}");
    }
}

/// AC-0X9RWDCN-20-RECORD
#[test]
fn ac_0x9rwdcn_20_record() {
    for (referenced, has_entry) in [("PRN-0001-KEEP", true), ("", false)] {
        let c = Confirming::new(&project(referenced, &[a()]));
        c.confirmed(&EARLIER);
        let record = c.0.read("spec/approvals/feature.yaml");
        println!("実際: {record}");
        assert_eq!(record.contains("spec/principles.yaml#PRN-0001"), has_entry);
        assert_eq!(record.contains("principles"), has_entry);
    }
}

/// AC-0X9RWDCN-20-RECORD（記録した原則の項目の、確認の画面での表示）
#[test]
fn ac_0x9rwdcn_20_record_shown() {
    let c = Confirming::new(&project("PRN-0001-KEEP", &[a()]));
    c.confirmed(&EARLIER);
    // 承認が有効なままだと画面が出ないので、機能仕様を書き換える
    c.0.write(FEATURE, format!("{}# 追記\n", c.0.read(FEATURE)));
    let shown = |declared: &[String]| {
        c.0.write(PRINCIPLES, principles(declared));
        c.0.git(&["config", "user.email", AUTHOR]);
        c.0.commit_all("原則と仕様の変更");
        let output = c.run(APPROVER, &["approve", "feature"], "n\n");
        println!("実際: {}{}", output.stdout, output.stderr);
        assert!(!output.stdout.contains("受容した警告）"));
        output.stdout
    };
    assert!(shown(&[a()]).contains(&format!("spec/principles.yaml#PRN-0001（参照する原則。前回から変わっていない）\n    今の文：{KEEP}\n")));
    let revised = shown(&[entry("PRN-0001-KEEP", "直した文", "[]")]);
    assert!(revised.contains("（参照する原則。前回の確認の後に文が変わった）\n    今の文：直した文\n"));
    let unreferenced = c.0.read(FEATURE).replace("    principles: [PRN-0001-KEEP]\n", "");
    c.0.write(FEATURE, unreferenced);
    assert!(shown(&[a()]).contains("spec/principles.yaml#PRN-0001（前回は参照していた原則。原則を削除したか、参照する要求が無くなった）"));
    c.0.write(PRINCIPLES, "principles: [\n");
    c.0.commit_all("原則のファイルを壊す");
    let output = c.run(APPROVER, &["approve", "feature"], "n\n");
    println!("実際: {}{}", output.stdout, output.stderr);
    assert!(output.stdout.contains("spec/principles.yaml#PRN-0001（前回は参照していた原則。spec/principles.yaml の誤りで、今の文を読めない）"));
}

const CODE: &str = "src/main/domain/loan.go";

/// path への書き込みを、実行の前のフックが拒否する理由。
fn refusal_of(c: &Confirming, path: &str) -> Option<String> {
    let output = enter(&["hook", "pre-tool-use"], &write_to(path).json(c.0.path()));
    let reason = denied(&output);
    println!("実際: {path} への書き込みの拒否={reason:?}");
    reason
}

fn about_principles(reason: Option<String>) -> bool {
    reason.is_some_and(|reason| reason.contains("原則") || reason.contains("principles"))
}

/// AC-0X9RWDCN-21-WRITE
#[test]
fn ac_0x9rwdcn_21_write() {
    let fresh = Confirming::new(&project("", &[a()]));
    assert_eq!(refusal_of(&fresh, PRINCIPLES), None);
    let c = Confirming::new(&project("", &[a()]));
    c.confirmed(&["field", "strategy", "model"]);
    for path in [PRINCIPLES, FEATURE, CODE] {
        assert!(!about_principles(refusal_of(&c, path)), "{path}");
    }
    let stale = all_confirmed();
    stale.0.write(PRINCIPLES, principles(&[entry("PRN-0001-KEEP", "直した文", "[]"), b()]));
    for path in [PRINCIPLES, FEATURE, CODE] {
        assert_eq!(refusal_of(&stale, path), None, "{path}");
    }
}

/// AC-0X9RWDCN-26-UNREADABLE
#[test]
fn ac_0x9rwdcn_26_unreadable_write() {
    let c = all_confirmed();
    c.0.write(PRINCIPLES, "principles: [\n");
    let shown = status(&c);
    for name in ["feature", "verify"] {
        assert!(line_of(&shown, name).contains("失効"), "{name}");
    }
    assert_eq!(refusal_of(&c, CODE), None);
    // 読めない間に確認し直しても、有効にならない
    c.signed(own_kind("feature"), "feature", APPROVER, "2026-01-01T07:00:00Z");
    assert!(!c.is_valid("feature"));
}

/// AC-0X9RWDCN-27-FILE-CHANGED
#[test]
fn ac_0x9rwdcn_27_feature_changed() {
    let c = all_confirmed();
    c.0.write(PRINCIPLES, principles(&[entry("PRN-0001-KEEP", "直した文", "[]"), b()]));
    c.0.write(FEATURE, c.0.read(FEATURE) + "# 変更\n");
    let reason = refusal_of(&c, CODE).unwrap();
    assert!(reason.contains("承認の有効な機能仕様がありません"), "{reason}");
}

/// AC-0X9RWDCN-28-REVIEWED
#[test]
fn ac_0x9rwdcn_28_reexamined_write() {
    let revised = all_confirmed();
    revised.0.write(PRINCIPLES, principles(&[entry("PRN-0001-KEEP", "直した文", "[]"), b()]));
    examined(&revised);
    let deleted = all_confirmed();
    deleted.0.write(PRINCIPLES, principles(&[b()]));
    for c in [revised, deleted] {
        assert_eq!(refusal_of(&c, CODE), None);
    }
}

/// AC-0X9RWDCN-23-HAND-RECORD
#[test]
fn ac_0x9rwdcn_23_hand_record() {
    for (dir, extra) in [("approvals", ""), ("panels", ""), ("approvals", "via: delegation\n")] {
        let c = awaiting_work("", &[a()], |c| {
            examined(c);
            hand_record(c, dir, extra);
        });
        let line = standing(&c);
        assert!(!line.contains("有効"), "{dir} {extra}: {line}");
        assert_eq!(complete(&c).code, 1, "{dir} {extra}");
    }
}

/// AC-0X9RWDCN-25-IN-PROGRESS
#[test]
fn ac_0x9rwdcn_25_in_progress() {
    let done = Confirming::new(&project("", &[a()]));
    verified(&done);
    let shown = status(&done);
    let next = next_of(&shown);
    assert!(next.contains("sdh examine principles") && !shown.contains(ALL_DONE), "{next}");
    let halfway = Confirming::new(&project("", &[a()]));
    halfway.confirmed(&["field", "strategy", "model"]);
    let shown = status(&halfway);
    let next = next_of(&shown);
    assert!(!next.contains("sdh examine principles") && next.contains("feature"), "{next}");
}

/// AC-0X9RWDCN-22-TEXT
#[test]
fn ac_0x9rwdcn_22_procedure() {
    let has = |path: &str, wants: &[&str]| {
        let text = repo_file(path);
        let missing: Vec<&&str> = wants.iter().filter(|want| !text.contains(**want)).collect();
        println!("実際: {path} に無い語={missing:?}");
        assert!(missing.is_empty(), "{path}");
    };
    let procedure = [
        "ストーリーを残したときと、人の答えが増えたときに",
        "比較し",
        "出し直しません",
        "原則の候補と迷った点を人に見せ",
        "聞かずに決める",
        "理由を書",
        "人に聞く",
        "「起きない」と判断しません",
        "どこがぶつかるか",
        "原則を直すか、要望を変えるかを、人が選び",
        "ストーリーに残し",
        "principles の欄",
        "受入基準とテスト",
        "安全側の動作とそのテストを残し",
        "何も削除しない",
        "両方残す",
        "停止して通知する",
        "確定した原則で答えが出る",
        "まれな異常時",
        "普段の使い方に関わる",
        "何かが失われる",
    ];
    has("skills/sdh-story/SKILL.md", &procedure);
    has("docs/04-tool.md", &procedure);
    for skill in ["change", "feature", "field", "implement", "migrate", "model", "observe", "panel", "repair", "status", "story", "strategy", "verify"] {
        has(&format!("skills/sdh-{skill}/SKILL.md"), &["「原則の扱い」で聞かずに決められる"]);
    }
    has("skills/sdh-run/SKILL.md", &["原則の候補を探します"]);
    for agent in ["spec-reviewer", "domain-reviewer", "code-reviewer", "panel-advocate", "panel-neutral", "panel-skeptic"] {
        has(&format!("agents/{agent}.md"), &["確定した原則", "要求が参照する原則の候補", "直して確定し直していない原則", "反していないか"]);
    }
}

/// E2E-0X9QYPWT-PRINCIPLE-ID
#[test]
fn e2e_0x9qypwt_principle_id() {
    let unknown = Confirming::new(&project("PRN-0009-KEEP", &[a()]));
    let output = check(&unknown);
    assert!(output.code == 1 && output.stdout.contains("原則 \"PRN-0009-KEEP\" は principles.yaml にありません"));
    for written in ["PRN-0001-KEEP", "PRN-0001", "PRN-0001-OTHER"] {
        let c = Confirming::new(&project(written, &[a()]));
        examined(&c);
        let output = check(&c);
        assert!(output.code == 0 && !output.stdout.contains("参照していません") && !output.stdout.contains("にありません"), "{written}");
    }
    let c = Confirming::new(&project("", &[a()]));
    examined(&c);
    assert!(check(&c).stdout.contains("原則 PRN-0001-KEEP を、受入基準を持つ要求が 1 件も参照していません"));
}

/// E2E-0X9R128A-PRINCIPLE-REVISE
#[test]
fn e2e_0x9r128a_principle_revise() {
    for written in ["PRN-0001-KEEP", "PRN-0001", "PRN-0001-OTHER"] {
        for declared in [vec![entry("PRN-0001-KEEP", "直した文", "[]")], vec![]] {
            let c = Confirming::new(&project(written, &[a()]));
            examined(&c);
            verified(&c);
            assert!(c.is_valid("feature") && c.is_valid("verify"), "{written}");
            c.0.write(PRINCIPLES, principles(&declared));
            assert!(!c.is_valid("feature") && !c.is_valid("verify"), "{written} {declared:?}");
        }
    }
}

/// E2E-0X9RA06W-PRINCIPLE-BLOCK
#[test]
fn e2e_0x9ra06w_principle_block() {
    for written in ["PRN-0001", "PRN-0001-OTHER"] {
        let fine = awaiting_work(written, &[a()], |c| {
            examined(c);
        });
        let shown = status(&fine);
        assert!(next_of(&shown).contains("人の承諾"), "{written}: {shown}");
        let candidate = awaiting_work(written, &[a()], |_| {});
        assert!(blocked_completion(&candidate).contains("sdh examine principles"));
    }
    let unreferenced = awaiting_work("", &[a()], |c| {
        examined(c);
    });
    blocked_completion(&unreferenced);
}
