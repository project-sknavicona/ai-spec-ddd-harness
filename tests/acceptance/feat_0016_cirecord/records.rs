//! 対象にする記録、記録の形と有効か、人の記録、一人で通した記録、結果の出し方。

use super::*;
use crate::support::spec_project::{HARNESS, SpecProject};

const HARNESS_FILE: &str = "spec/harness.yaml";
const MODEL_RECORD: &str = "spec/approvals/model.yaml";
/// 一人で通した、model の審査の記録。
const SOLO_RECORD: &str = "spec/examinations/model.yaml";
const WRONG_FORM: &str = "記録の形（format・kind・bundle）が、保存場所と合っていません。sdh コマンド以外で書かれた疑いがあります";
/// 一人で通す人。harness.yaml を書いた AUTHOR とは別の人にする。
const SOLO: &str = "solo@example.com";

#[test]
fn ac_0016_06_target() {
    let c = Confirming::new(&full_project());
    let record = |by: &str, at: &str| c.signed(SignoffKind::Examination, "field", by, at);
    c.0.git(&["branch", "topic"]);
    record(AUTHOR, "2026-01-01T01:00:00Z");
    c.commit_as(AUTHOR);
    c.0.git(&["checkout", "-q", "topic"]);
    record(AUTHOR, "2026-01-01T02:00:00Z");
    c.commit_as(AUTHOR);
    assert_accepted(&ci(&c.0, &[]));
    // 競合を直すときに、どちらの親とも違う記録にする
    c.0.git(&["merge", "-q", "-s", "ours", "--no-commit", "main"]);
    record(APPROVER, "2026-01-01T03:00:00Z");
    c.commit_as(AUTHOR);
    assert_eq!(c.0.git(&["rev-list", "--parents", "-n", "1", "HEAD"]).split(' ').count(), 3, "マージコミットではない");
    assert_rejected(&ci(&c.0, &[]), &[(FIELD_RECORD, "記録の by（reviewer@example.com）と、記録をコミットした人（dev@example.com）が違います")]);
}

#[test]
fn ac_0016_07_target() {
    let w = Workspace::empty();
    w.init_git(AUTHOR);
    for (path, content) in &full_project().files().0 {
        w.write(&format!("apps/a/{path}"), content);
    }
    w.write(&format!("apps/a/{FIELD_RECORD}"), "format: sdh/signoff@1\nkind: approval\nbundle: field\n");
    w.commit_all("仕様と誤った記録");
    assert_rejected(&ci(&w, &["--root", "apps/a"]), &[(FIELD_RECORD, WRONG_FORM)]);
    let head = w.git(&["rev-parse", "HEAD"]);
    let event = format!(r#"{{"before":"","after":"{head}"}}"#);
    let output = ci_in_actions(&w, &["--root", "apps/a"], Some(&event));
    assert_eq!((output.code, output.stdout), (1, format!("::error file=apps/a/{FIELD_RECORD}::{WRONG_FORM}\n")));
}

#[test]
fn ac_0016_08_target() {
    let c = Confirming::new(&full_project());
    commit_wrong(&c, "field");
    assert_eq!(ci(&c.0, &[]).code, 1);
    c.0.remove(FIELD_RECORD);
    c.commit_as(AUTHOR);
    assert_accepted(&ci(&c.0, &[]));
}

#[test]
fn ac_0016_09_target() {
    let c = Confirming::new(&full_project());
    let examine = |at: &str| {
        c.signed(SignoffKind::Examination, "field", AUTHOR, at);
        c.commit_as(AUTHOR);
    };
    examine("2026-01-01T01:00:00Z");
    let first = c.0.read(FIELD_RECORD);
    c.commit(FIELD, &(c.0.read(FIELD) + "# 注釈\n"));
    // 復元したのでなければ、失効した記録は誤りになる
    assert_rejected(&ci(&c.0, &[]), &[(FIELD_RECORD, "field の審査は有効ではありません")]);
    examine("2026-01-01T02:00:00Z");
    assert_eq!(c.run(AUTHOR, &["undo", "-y"], "").code, 0);
    c.commit_as(AUTHOR);
    assert_eq!(c.0.read(FIELD_RECORD), first);
    assert!(!c.is_valid("field"));
    assert_accepted(&ci(&c.0, &[]));
}

#[test]
fn ac_0016_10_valid() {
    for (from, to) in [("kind: examination", "kind: approval"), ("bundle: field", "bundle: strategy"), ("sdh/signoff@1", "sdh/signoff@2")] {
        let c = Confirming::new(&full_project());
        c.signed(SignoffKind::Examination, "field", AUTHOR, "2026-01-01T01:00:00Z");
        c.replace(FIELD_RECORD, from, to);
        c.commit_as(AUTHOR);
        assert_rejected(&ci(&c.0, &[]), &[(FIELD_RECORD, WRONG_FORM)]);
    }
}

/// field・strategy・model を APPROVER が確認し、自分でコミットした案件。
fn approved_model() -> Confirming {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy", "model"]);
    c.commit_as(APPROVER);
    c
}

#[test]
fn ac_0016_11_valid() {
    let c = approved_model();
    assert_accepted(&ci(&c.0, &[]));
    c.commit(MODEL, &(c.0.read(MODEL) + "# 注釈\n"));
    assert_rejected(&ci(&c.0, &[]), &[(MODEL_RECORD, "model の承認は有効ではありません（記録の後に変わったファイルがある：spec/contexts/main/model.yaml）")]);
}

#[test]
fn ac_0016_12_valid() {
    let c = Confirming::new(&full_project());
    c.commit(FIELD_RECORD, "by: [\n");
    assert_rejected(&ci(&c.0, &[]), &[(FIELD_RECORD, "spec/examinations/field.yaml を読めません: ")]);
}

#[test]
fn ac_0016_13_person() {
    let run = |by: &str, committer: &str| {
        let c = Confirming::new(&full_project());
        commit_record(&c, SignoffKind::Examination, "field", by, committer);
        ci(&c.0, &[])
    };
    assert_rejected(&run("a@example.com", "b@example.com"), &[(FIELD_RECORD, "記録の by（a@example.com）と、記録をコミットした人（b@example.com）が違います")]);
    assert_accepted(&run("A@Example.com", "a@example.com"));
}

#[test]
fn ac_0016_14_person() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy"]);
    c.commit_as(APPROVER);
    commit_record(&c, SignoffKind::Approval, "model", AUTHOR, AUTHOR);
    let output = ci(&c.0, &[]);
    let want = "spec/contexts/main/model.yaml を最後に書いた人（dev@example.com）が、model を承認しています。承認は書いた人以外しかできません";
    assert_eq!(output.code, 1);
    assert!(output.stdout.lines().any(|line| line == format!("[エラー] {MODEL_RECORD}  {want}")));
}

#[test]
fn ac_0016_15_person() {
    let c = Confirming::new(&full_project());
    commit_record(&c, SignoffKind::Examination, "field", AUTHOR, AUTHOR);
    assert_accepted(&ci(&c.0, &[]));
}

#[test]
fn ac_0016_16_person() {
    let c = approved_model();
    let written = c.0.read(MODEL);
    for content in [written.clone() + "# 注釈\n", written] {
        c.0.write(MODEL, content);
        c.commit_as(APPROVER);
    }
    assert_eq!(c.0.git(&["log", "-1", "--format=%ae", "--", MODEL]), APPROVER);
    assert_accepted(&ci(&c.0, &[]));
}

/// SOLO が一人で通せる条件を持つ harness.yaml。
fn solo_harness() -> String {
    format!("{HARNESS}review:\n  solo:\n    stages: [model]\n    trusted: [{SOLO}]\n")
}

/// SOLO が model を書き、is_reviewed なら AI レビューを記録してから、一人で通した案件。
fn solo_model(project: &SpecProject, is_reviewed: bool) -> Confirming {
    let c = Confirming::new(project);
    c.confirmed(&["field", "strategy"]);
    c.commit_as(APPROVER);
    if is_reviewed {
        assert_eq!(c.reviewed("model", "").code, 0);
    }
    commit_record(&c, SignoffKind::Examination, "model", SOLO, SOLO);
    c
}

#[test]
fn ac_0016_17_solo() {
    let c = solo_model(&full_project().with(HARNESS_FILE, &solo_harness()), true);
    assert_accepted(&ci(&c.0, &[]));
}

#[test]
fn ac_0016_18_solo() {
    let untrusted = solo_harness().replace(SOLO, "other@example.com");
    let c = solo_model(&full_project().with(HARNESS_FILE, &untrusted), true);
    let want = "model を一人で通した人（solo@example.com）が、信頼する作者の一覧（review.solo.trusted）に入っていません";
    assert_rejected(&ci(&c.0, &[]), &[(SOLO_RECORD, want)]);
    let c = solo_model(&full_project().with(HARNESS_FILE, &solo_harness()), false);
    assert_rejected(&ci(&c.0, &[]), &[(SOLO_RECORD, "model を一人で通していますが、AI レビューの記録がありません")]);
}

#[test]
fn ac_0016_19_solo() {
    let c = solo_model(&full_project().with(HARNESS_FILE, &solo_harness()), true);
    let before = c.0.git(&["rev-parse", "HEAD"]);
    c.0.write(HARNESS_FILE, c.0.read(HARNESS_FILE) + "# 注釈\n");
    c.commit_as(SOLO);
    let want = "model を一人で通した人（solo@example.com）が、同じ範囲で spec/harness.yaml（一人で通す条件のあるファイル）を変えています";
    assert_rejected(&ci(&c.0, &[]), &[(SOLO_RECORD, want)]);
    // 範囲の外で変えたものは、誤りにしない
    assert_accepted(&ci(&c.0, &["--head", &before]));
}

#[test]
fn ac_0016_28_solo() {
    const NEEDS_APPROVAL: &str = "model は、一人では通せません（書いた人以外の承認が要る）：";
    let first_problem = |project: &SpecProject| {
        let output = ci(&solo_model(project, true).0, &[]);
        assert_eq!(output.code, 1);
        output.stdout.lines().find(|line| line.contains(NEEDS_APPROVAL)).expect("一人では通せない理由が無い").to_string()
    };
    assert!(first_problem(&full_project()).contains("一人で通す条件（review.solo）が書かれていない"));
    let two = full_project()
        .with(HARNESS_FILE, &(solo_harness() + "    max_contexts: 1\n"))
        .replacing(FIELD, "contexts: [main]", "contexts: [main, other]")
        .replacing("spec/strategic/context-map.yaml", "  - name: main\n", "  - name: main\n  - name: other\n")
        .with("spec/contexts/other/model.yaml", "format: sdh/model@1\ncontext: other\n");
    assert!(first_problem(&two).contains("2 個のコンテキストにまたがる（上限 1）"));
}

#[test]
fn ac_0016_25_output() {
    let c = Confirming::new(&full_project());
    commit_wrong(&c, "field");
    commit_wrong(&c, "strategy");
    let output = ci(&c.0, &[]);
    let mut lines: Vec<&str> = output.stdout.lines().collect();
    lines.sort();
    let want = [FIELD_RECORD, STRATEGY_RECORD].map(|file| format!("[エラー] {file}  {WRONG_COMMITTER}"));
    assert_eq!((output.code, lines), (1, want.iter().map(String::as_str).collect()));
}

#[test]
fn ac_0016_26_output() {
    let c = Confirming::new(&full_project());
    c.signed(SignoffKind::Examination, "field", "a@example.com", "2026-01-01T01:00:00Z");
    c.replace(FIELD_RECORD, "by: a@example.com", r#"by: "50%\r\nb@example.com""#);
    c.commit_as(AUTHOR);
    let head = c.0.git(&["rev-parse", "HEAD"]);
    let output = ci_in_actions(&c.0, &[], Some(&format!(r#"{{"before":"","after":"{head}"}}"#)));
    let want = format!("::error file={FIELD_RECORD}::記録の by（50%25%0D%0Ab@example.com）と、記録をコミットした人（dev@example.com）が違います\n");
    assert_eq!((output.code, output.stdout), (1, want));
    let no_file = ci_in_actions(&c.0, &["--base", "nosuch"], None);
    assert!(no_file.code == 1 && no_file.stdout.starts_with("::error::git の履歴を読めません: "));
}

#[test]
fn ac_0016_27_output() {
    let c = Confirming::new(&full_project());
    assert_accepted(&ci(&c.0, &[]));
}

/// 前の版の、機能ごとの記録は、今の工程成果物の名前として読めないので、有効でないとする（0.9.19 と同じ）。
#[test]
fn record_of_an_old_name_is_not_valid() {
    let c = Confirming::new(&full_project());
    let file = "spec/approvals/feature-FEAT-0001.yaml";
    c.0.write(file, format!("format: sdh/signoff@1\nkind: approval\nbundle: feature:FEAT-0001\nby: {APPROVER}\n"));
    c.commit_as(APPROVER);
    let want = "feature:FEAT-0001 の承認は有効ではありません（工程成果物 feature は、機能全部をまとめて確認します";
    assert_rejected(&ci(&c.0, &[]), &[(file, want)]);
}
