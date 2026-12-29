//! AI の合議で書いた記録と、根拠にした委任。

use sdh::confirmation::domain::delegation::Delegation;

use super::*;
use crate::support::merging;
use crate::support::spec_project::SpecProject;

const FIELD_PANEL: &str = "spec/panels/field.yaml";
const DELEGATED_AT: &str = "2026-01-02T10:00:00Z";

/// APPROVER の委任をコミットし、field の合議が通った案件。合議の記録は、まだコミットしていない。
fn field_by_panel() -> Confirming {
    entrusted(&full_project(), APPROVER, "field")
}

/// committer が委任をコミットし、name の合議が通った案件。
fn entrusted(project: &SpecProject, committer: &str, name: &str) -> Confirming {
    let c = Confirming::new(project);
    let mut records = c.files().delegations().unwrap();
    records.add(Delegation::new("STORY-0001", false, APPROVER, DELEGATED_AT));
    c.files().save_delegations(&records).unwrap();
    c.commit_as(committer);
    if name == "model" {
        c.confirmed(&["field", "strategy"]);
        c.commit_as(APPROVER);
        assert_eq!(c.reviewed("model", "").code, 0);
    }
    assert_eq!(c.panel(name, &c.votes(name, 5)).code, 0);
    c
}

/// AUTHOR が記録をコミットしてから検査する。
fn committed(c: &Confirming) -> Output {
    c.commit_as(AUTHOR);
    ci(&c.0, &[])
}

const IN_PANEL: &str = "field を AI の合議で確認していますが、";

#[test]
fn ac_0016_20_panel() {
    let c = field_by_panel();
    assert!(c.0.read(FIELD_RECORD).contains("by: ai-panel"));
    assert_accepted(&committed(&c));
}

#[test]
fn ac_0016_21_panel() {
    let changed = |change: &dyn Fn(&Confirming)| {
        let c = field_by_panel();
        change(&c);
        committed(&c)
    };
    let recorded = |c: &Confirming| c.with(|p| p.snapshot(&bundle("field")).unwrap())[0].blob.clone();
    let cases: [(&dyn Fn(&Confirming), &str); 4] = [
        (&|c| c.0.remove(FIELD_PANEL), "AI の合議の記録（spec/panels/field.yaml）がありません"),
        (&|c| c.replace(FIELD_PANEL, "result: approved", "result: rejected"), "AI の合議の記録が、通った（approved）ものではありません"),
        (&|c| c.replace(FIELD_PANEL, &recorded(c), "sha1:0"), "AI の合議で確認した内容と、記録の内容が違います"),
        (&|c| {
            let votes = c.0.read(FIELD_PANEL).replacen("vote: approve", "vote: reject", 3);
            c.0.write(FIELD_PANEL, votes);
        }, "賛成が 2 票で、過半数になっていません"),
    ];
    for (change, want) in cases {
        assert_rejected(&changed(change), &[(FIELD_RECORD, &format!("{IN_PANEL}{want}"))]);
    }
}

/// field の記録の日時を at にする。
fn at(c: &Confirming, at: &str) {
    c.date(FIELD_RECORD, at);
}

/// verify を、日時 at に人が確認した記録を用意する。検査の対象にしないよう、先にコミットする。
fn verified(c: &Confirming, at: &str) -> String {
    c.signed(SignoffKind::Approval, "verify", APPROVER, at);
    c.0.git(&["add", "spec/approvals"]);
    c.0.git(&["commit", "-q", "-m", "verify"]);
    c.0.git(&["rev-parse", "HEAD"])
}

#[test]
fn ac_0016_22_panel() {
    let revoke = |c: &Confirming| {
        let mut records = c.files().delegations().unwrap();
        let latest = records.latest().unwrap().clone();
        records.revoke(&latest, "2026-01-02T12:00:00Z");
        c.files().save_delegations(&records).unwrap();
    };
    let run = |change: &dyn Fn(&Confirming)| {
        let c = field_by_panel();
        change(&c);
        committed(&c)
    };
    let rejected = |change: &dyn Fn(&Confirming), want: &str| assert_rejected(&run(change), &[(FIELD_RECORD, &format!("{IN_PANEL}{want}"))]);
    // (1) 根拠の委任が無い
    rejected(
        &|c| c.replace(FIELD_PANEL, "delegation: \"2026-01-02T10:00:00Z\"", "delegation: \"2026-01-01T10:00:00Z\""),
        "合議の根拠にした委任（2026-01-01T10:00:00Z）が、spec/delegations.yaml にありません",
    );
    // (2) ストーリーが違う
    rejected(&|c| c.replace(FIELD_PANEL, "story: STORY-0001", "story: STORY-0002"), "合議のストーリー（STORY-0002）と、委任のストーリー（STORY-0001）が違います");
    // (3) 委任より古い。同じ日時なら誤りにしない
    rejected(&|c| at(c, "2026-01-02T09:59:59Z"), "委任より前の日時の記録です");
    assert_accepted(&run(&|c| at(c, DELEGATED_AT)));
    // (4) やめた日時と同じか、それより新しい
    for revoked in ["2026-01-02T12:00:00Z", "2026-01-02T12:00:01Z"] {
        rejected(
            &|c| {
                revoke(c);
                at(c, revoked);
            },
            "委任は 2026-01-02T12:00:00Z にやめられています。その後の記録です",
        );
    }
    assert_accepted(&run(&|c| {
        revoke(c);
        at(c, "2026-01-02T11:59:59Z");
    }));
    // (5) 委任で確認した verify より新しい。同じ日時なら誤りにしない
    let after_verify = |recorded_at: &str| {
        let c = field_by_panel();
        let base = verified(&c, "2026-01-03T10:00:00Z");
        at(&c, recorded_at);
        c.commit_as(AUTHOR);
        ci(&c.0, &["--base", &base])
    };
    let want = "委任は verify の確認（2026-01-03T10:00:00Z）で使い終わっています。その後の記録です";
    assert_rejected(&after_verify("2026-01-03T10:00:01Z"), &[(FIELD_RECORD, &format!("{IN_PANEL}{want}"))]);
    assert_accepted(&after_verify("2026-01-03T10:00:00Z"));
}

#[test]
fn ac_0016_23_panel() {
    let c = entrusted(&full_project(), AUTHOR, "field");
    let want = "委任（2026-01-02T10:00:00Z）の by（reviewer@example.com）と、委任をコミットした人（dev@example.com）が違います";
    assert_rejected(&committed(&c), &[(FIELD_RECORD, &format!("{IN_PANEL}{want}"))]);
}

#[test]
fn ac_0016_24_panel() {
    let c = entrusted(&full_project(), APPROVER, "model");
    let (approved, examined) = ("spec/approvals/model.yaml", "spec/examinations/model.yaml");
    c.0.write(examined, c.0.read(approved).replace("kind: approval", "kind: examination"));
    c.0.remove(approved);
    assert_rejected(&committed(&c), &[(examined, "model の AI の合議の記録は、承認の記録でなければなりません")]);
}

/// 委任の記録に delegation を足して、committer がコミットする。先頭に足すかを選ぶ。
fn commit_delegation(c: &Confirming, delegation: Delegation, is_first: bool, committer: &str) {
    let mut records = c.files().delegations().unwrap();
    records.delegations.insert(if is_first { 0 } else { records.delegations.len() }, delegation);
    c.files().save_delegations(&records).unwrap();
    c.commit_as(committer);
}

#[test]
fn ac_0016_31_same_time() {
    let c = Confirming::new(&full_project());
    commit_delegation(&c, Delegation::new("STORY-0002", false, AUTHOR, DELEGATED_AT), true, AUTHOR);
    commit_delegation(&c, Delegation::new("STORY-0001", false, APPROVER, DELEGATED_AT), false, APPROVER);
    assert_eq!(c.panel("field", &c.votes("field", 5)).code, 0);
    assert_accepted(&committed(&c));
}

#[test]
fn ac_0016_32_copied() {
    let copied = "委任（2026-01-02T10:00:00Z）の by（reviewer@example.com）と、委任をコミットした人（dev@example.com）が違います";
    // STORY-0001 の合議の記録を、写した委任の STORY-0002 のものにする
    let of_other_story = |c: &Confirming| c.replace(FIELD_PANEL, "story: STORY-0001", "story: STORY-0002");
    let added = field_by_panel();
    commit_delegation(&added, Delegation::new("STORY-0002", false, APPROVER, DELEGATED_AT), false, AUTHOR);
    let rewritten = field_by_panel();
    rewritten.replace("spec/delegations.yaml", "story: STORY-0001", "story: STORY-0002");
    rewritten.commit_as(AUTHOR);
    for c in [added, rewritten] {
        of_other_story(&c);
        assert_rejected(&committed(&c), &[(FIELD_RECORD, &format!("{IN_PANEL}{copied}"))]);
    }
}

/// 写した委任を、マージのコミットの中で足しても見つける。
#[test]
fn a_delegation_copied_in_a_merge_commit_is_found() {
    let c = field_by_panel();
    c.commit_as(APPROVER);
    merging::diverged(&c.0, &|w| assert!(w.write("a", "").path().exists()), &|w| assert!(w.write("b", "").path().exists()));
    merging::start_merge(&c.0);
    commit_delegation(&c, Delegation::new("STORY-0002", false, APPROVER, DELEGATED_AT), false, AUTHOR);
    c.replace(FIELD_PANEL, "story: STORY-0001", "story: STORY-0002");
    let output = committed(&c);
    assert!(output.code == 1 && output.stdout.contains("委任をコミットした人（dev@example.com）が違います"));
}

/// 読めない版が委任の日時を含むなら、後の人がコミットしたものとはみなさない。
#[test]
fn an_unreadable_version_is_not_skipped() {
    let c = Confirming::new(&full_project());
    c.commit("spec/delegations.yaml", &format!("<<<<<<< HEAD\nat: {DELEGATED_AT}\n"));
    c.0.remove("spec/delegations.yaml");
    commit_delegation(&c, Delegation::new("STORY-0001", false, APPROVER, DELEGATED_AT), false, APPROVER);
    assert_eq!(c.panel("field", &c.votes("field", 5)).code, 0);
    let output = committed(&c);
    assert!(output.code == 1 && output.stdout.contains("をコミットした人を確かめられません"));
}

/// 作者のメールアドレスを空にしてコミットした委任を、後で同じファイルを変えた人のものとはみなさない。
#[test]
fn a_commit_without_an_author_address_is_not_skipped() {
    // 任せた人（by）も空なら同じ人、とはみなさない
    for by in [APPROVER, ""] {
        let c = Confirming::new(&full_project());
        let mut records = c.files().delegations().unwrap();
        records.add(Delegation::new("STORY-0001", false, by, DELEGATED_AT));
        c.files().save_delegations(&records).unwrap();
        c.0.git(&["add", "-A"]);
        c.0.git(&["commit", "-qm", "写した委任", "--author=x <>"]);
        assert_eq!(c.panel("field", &c.votes("field", 5)).code, 0);
        c.commit_as(AUTHOR);
        commit_delegation(&c, Delegation::new("STORY-0002", false, APPROVER, "2026-01-01T00:00:00Z"), true, APPROVER);
        let output = ci(&c.0, &["--base", "HEAD~2", "--head", "HEAD"]);
        assert!(output.code == 1 && output.stdout.contains("委任をコミットした人（）が違います"));
    }
}
