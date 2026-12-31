//! FEAT-0013-PANEL の受入テスト：審査・承認の委任と、AI の合議。

use sdh::confirmation::domain::delegation::{Delegation, DelegationRecords, DelegationState};
use sdh::confirmation::domain::panel::Panel;
use sdh::verdict::domain::confirmed::SignoffKind;

use super::feat_0012_signoff::receipt::with_untraceable_change;
use super::feat_0012_signoff::solo::SOLO;
use super::support::confirming::*;
use super::support::merging;
use super::support::planned::{confirm_to_feature, deferred, ordering, report_of, with_coupon, with_purchase};
use super::support::run_sdh;
use super::support::spec_project::{HARNESS, SpecProject};

const FIELD: &str = "spec/field.yaml";
const DELEGATIONS: &str = "spec/delegations.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const NOT_ENTRUSTED: &str = "AI に任されていません";
const NOTHING_TO_REPEAT: &str = "確認し直すことはありません";

fn delegate(c: &Confirming, args: &[&str], answer: &str) -> super::support::Output {
    c.run(AUTHOR, &[&["delegate"], args].concat(), answer)
}

/// 日時が at の委任を足す。
fn entrust(c: &Confirming, is_change: bool, at: &str) {
    let mut records = c.files().delegations().unwrap();
    records.add(Delegation::new("STORY-0001", is_change, AUTHOR, at));
    c.files().save_delegations(&records).unwrap();
}

/// 委任が有効な案件。
fn entrusted(project: &SpecProject) -> Confirming {
    let c = Confirming::new(project);
    entrust(&c, false, "2026-01-02T00:00:00Z");
    c
}

fn delegations(c: &Confirming) -> DelegationRecords {
    let records = c.files().delegations().unwrap();
    println!("実際: 委任={records:?}");
    records
}

fn delegation(c: &Confirming) -> DelegationState {
    let state = c.with(|p| p.delegation_state());
    println!("実際: 委任の状態={state:?}");
    state
}

/// 工程成果物を、日時 at に確認した記録を用意してから、委任の状態を求める。
fn delegation_after(c: &Confirming, name: &str, at: &str) -> DelegationState {
    c.signed(SignoffKind::Approval, name, APPROVER, at);
    delegation(c)
}

fn vote_record(c: &Confirming, name: &str) -> Panel {
    c.files().panel(&bundle(name)).unwrap().expect("合議の記録が無い")
}

/// field の要判断事項が F6:field-out だけの案件。
fn with_out_of_field() -> SpecProject {
    full_project().replacing(FIELD, "external_contracts: []\n", "external_contracts: []\nout_of_field: [{ item: 決済, reason: r }]\n")
}

#[test]
fn ac_0013_01_delegate() {
    for (args, cycle) in [(&["--story", "STORY-0001", "-y"][..], "new"), (&["--story", "STORY-0001", "--change", "-y"], "change")] {
        let c = Confirming::new(&full_project());
        assert_eq!(delegate(&c, args, "").code, 0);
        let written = c.0.read(DELEGATIONS);
        println!("実際: {DELEGATIONS}={written}");
        let want = format!("format: sdh/delegations@1\ndelegations:\n    - story: STORY-0001\n      cycle: {cycle}\n      by: {AUTHOR}\n      at: \"");
        assert!(written.starts_with(&want) && written.contains("      until: completed\n") && !written.contains("revoked_at"));
    }
}

#[test]
fn ac_0013_02_delegate() {
    let c = Confirming::new(&full_project());
    assert_eq!(delegate(&c, &["-y"], "").code, 2);
    let unknown = delegate(&c, &["--story", "STORY-9999", "-y"], "");
    assert!(unknown.code == 2 && unknown.stderr.contains("ストーリー STORY-9999 はありません（spec/stories/）"));
}

#[test]
fn ac_0013_03_delegate() {
    let c = entrusted(&full_project());
    let again = delegate(&c, &["--story", "STORY-0001", "-y"], "");
    assert!(again.code == 1 && again.stderr.contains("もう AI に任せています"));
    assert_eq!(delegations(&c).delegations.len(), 1);
}

#[test]
fn ac_0013_04_delegate() {
    let c = Confirming::new(&full_project());
    let refused = delegate(&c, &["--story", "STORY-0001"], "n\n");
    assert!(refused.code == 1 && refused.stdout.contains("任せませんでした"));
    assert_eq!(c.run("", &["delegate", "--story", "STORY-0001"], "y\n").code, 2);
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0013_05_revoke() {
    let c = entrusted(&full_project());
    assert_eq!(delegate(&c, &["--revoke", "-y"], "").code, 0);
    assert!(!delegations(&c).delegations[0].revoked_at.is_empty());
    let refused = c.panel("field", &votes(3));
    assert!(refused.code == 1 && refused.stderr.contains(NOT_ENTRUSTED));
}

#[test]
fn ac_0013_06_revoke() {
    let output = delegate(&Confirming::new(&full_project()), &["--revoke"], "y\n");
    assert_eq!((output.code, output.stderr.trim_end()), (1, "今、AI に任せている作業はありません"));
}

#[test]
fn ac_0013_07_revoke() {
    let c = entrusted(&full_project());
    let output = delegate(&c, &["--revoke"], "n\n");
    assert!(output.code == 1 && output.stdout.ends_with("やめませんでした\n"));
    assert_eq!(delegation(&c), DelegationState::Active);
}

#[test]
fn ac_0013_08_cycle() {
    let c = Confirming::new(&full_project());
    entrust(&c, false, "2026-01-02T10:00:00Z");
    assert_eq!(delegation_after(&c, "feature", "2026-01-02T11:00:00Z"), DelegationState::Active);
    for (at, is_used) in [("2026-01-02T09:59:00Z", false), ("2026-01-02T10:00:00Z", true), ("2026-01-02T10:01:00Z", true)] {
        let want = if is_used { DelegationState::Used(at.into()) } else { DelegationState::Active };
        assert_eq!(delegation_after(&c, "verify", at), want);
    }
}

fn story_change(id: &str) -> String {
    change(id, "Loan", "story: STORY-0001\n")
}

#[test]
fn ac_0013_09_cycle() {
    let c = Confirming::new(&full_project());
    entrust(&c, true, "2026-01-02T00:00:00Z");
    let at = "2026-01-03T00:00:00Z";
    assert_eq!(delegation_after(&c, "verify", at), DelegationState::Active);
    c.0.write("spec/changes/CHG-0001.yaml", story_change("CHG-0001")).write("spec/changes/CHG-0002.yaml", story_change("CHG-0002"));
    assert_eq!(delegation_after(&c, "change:CHG-0001", at), DelegationState::Active);
    assert_eq!(delegation_after(&c, "change:CHG-0002", at), DelegationState::Used(at.into()));
}

#[test]
fn ac_0013_10_cycle() {
    let c = Confirming::new(&full_project());
    // 01:00Z に当たる
    entrust(&c, false, "2026-12-01T10:00:00+09:00");
    let at = "2026-12-01T01:30:00Z";
    assert_eq!(delegation_after(&c, "verify", at), DelegationState::Used(at.into()));
}

#[test]
fn ac_0013_11_cycle() {
    let c = entrusted(&full_project());
    let at = "2026-01-03T00:00:00Z";
    assert_eq!(delegation_after(&c, "verify", at), DelegationState::Used(at.into()));
    entrust(&c, false, "2026-01-04T00:00:00Z");
    assert_eq!(delegation(&c), DelegationState::Active);
}

#[test]
fn ac_0013_33_cycle() {
    let c = entrusted(&full_project());
    let at = "2026-01-03T00:00:00Z";
    assert_eq!(delegation_after(&c, "verify", at), DelegationState::Used(at.into()));
    assert_eq!(c.run(APPROVER, &["undo", "-y"], "").code, 0);
    assert_eq!(delegation(&c), DelegationState::Active);
}

#[test]
fn ac_0013_34_cycle() {
    let c = Confirming::new(&full_project().with("spec/changes/CHG-0001.yaml", &story_change("CHG-0001")));
    entrust(&c, true, "2026-01-02T00:00:00Z");
    let at = "2026-01-03T00:00:00Z";
    assert_eq!(delegation_after(&c, "change:CHG-0001", at), DelegationState::Used(at.into()));
    c.0.write("spec/changes/CHG-0002.yaml", story_change("CHG-0002"));
    assert_eq!(delegation(&c), DelegationState::Active);
}

#[test]
fn ac_0013_36_cycle() {
    let project = full_project().with("spec/changes/CHG-9999.yaml", &story_change("CHG-9999")).with("spec/changes/CHG-10000.yaml", &story_change("CHG-10000"));
    let at = "2026-01-03T00:00:00Z";
    for (id, want) in [("CHG-10000", DelegationState::Active), ("CHG-9999", DelegationState::Used(at.into()))] {
        let c = Confirming::new(&project);
        entrust(&c, true, "2026-01-02T10:00:00Z");
        let got = delegation_after(&c, &format!("change:{id}"), at);
        println!("実際: {id} を確認した後={got:?}");
        assert_eq!(got, want);
    }
}

#[test]
fn ac_0013_35_cycle() {
    let c = entrusted(&full_project());
    let at = "2026-01-03T00:00:00Z";
    assert_eq!(delegation_after(&c, "verify", at), DelegationState::Used(at.into()));
    entrust(&c, false, "2026-01-04T00:00:00Z");
    assert_eq!(delegate(&c, &["--revoke", "-y"], "").code, 0);
    assert_eq!(c.run(APPROVER, &["undo", "-y"], "").code, 0);
    assert_eq!(delegation(&c), DelegationState::Revoked);
    let refused = c.panel("field", &votes(3));
    assert!(refused.code == 1 && refused.stderr.contains(NOT_ENTRUSTED));
}

#[test]
fn ac_0013_12_guard() {
    let c = Confirming::new(&full_project());
    let refused = c.panel("field", &votes(3));
    assert!(refused.code == 1 && refused.stderr.contains(NOT_ENTRUSTED));
    assert!(!c.exists("spec/panels"));
}

#[test]
fn ac_0013_13_guard() {
    let c = entrusted(&full_project());
    c.confirmed(&["field"]);
    let refused = c.panel("field", &votes(3));
    assert!(refused.code == 1 && refused.stderr.contains(NOTHING_TO_REPEAT));
}

#[test]
fn ac_0013_14_guard() {
    let c = entrusted(&full_project().with("spec/harness.yaml", &format!("{HARNESS}review:\n  rework:\n    rounds: 1\n")));
    c.confirmed(&["field"]);
    c.commit(FIELD, &(c.0.read(FIELD) + "# 変更\n"));
    let before = c.records();
    let refused = c.panel("strategy", &c.votes("strategy", 3));
    assert!(refused.code == 1 && refused.stderr.contains("前の工程 field の確認が有効ではありません"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_15_guard() {
    let c = entrusted(&full_project());
    // field と strategy は、AI レビューの記録が無くても通る
    for name in ["field", "strategy"] {
        assert_eq!(c.panel(name, &c.votes(name, 3)).code, 0);
    }
    let refused = c.panel("model", &votes(3));
    assert!(refused.code == 1 && refused.stdout.contains("AI レビューの記録がありません"));
}

#[test]
fn ac_0013_16_guard() {
    let c = entrusted(&full_project());
    c.confirmed(&["field", "strategy", "model", "feature"]).receipt(&[("0001-01", "fail")], false);
    assert_eq!(c.reviewed("verify", "").code, 0);
    let before = c.records();
    let refused = c.panel("verify", &c.votes("verify", 3));
    assert!(refused.code == 1 && refused.stdout.contains("受領証で、通っていない受入基準があります"));
    assert_eq!(c.records(), before);

    let c = entrusted(&full_project().replacing(FIELD, "contexts: [main]", "contexts: [main, none]"));
    let before = c.records();
    let refused = c.panel("field", &c.votes("field", 3));
    assert!(refused.code == 1 && refused.stdout.contains("field に関わるエラーが 1 件あります"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_17_guard() {
    let c = entrusted(&full_project());
    assert_eq!(c.run(AUTHOR, &["panel", "field"], "").code, 2);
    assert_eq!(c.run(AUTHOR, &["panel", "--from", c.0.join("none.yaml").to_str().unwrap(), "field"], "").code, 2);
    assert_eq!(c.panel("x", &votes(3)).code, 2);
}

/// 票のファイルが使えないことを、want を含む文で示し、何も記録しない。
fn is_unusable(input: &str, want: &str) {
    let c = entrusted(&full_project());
    let before = c.records();
    let output = c.panel("field", input);
    assert_eq!(output.code, 2);
    assert!(output.stderr.contains(want), "{want}");
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_18_votes() {
    let want = "票は 3 票要ります（賛成派 1・中立 1・反対派 1）。今は";
    let two: String = votes(3).lines().take(3).map(|line| format!("{line}\n")).collect();
    is_unusable(&two, &format!("{want} 2 票です"));
    is_unusable(&five_votes(5), &format!("{want} 5 票です"));
}

#[test]
fn ac_0013_19_votes() {
    is_unusable(&votes(3).replacen("stance: skeptic", "stance: advocate", 1), "立場 advocate の票は 1 票要ります（今は 2 票）");
}

#[test]
fn ac_0013_20_votes() {
    is_unusable(&votes(3).replace("panelist: p0", "panelist: a").replace("panelist: p1", "panelist: \" a \""), "が重なっています。1 体が 1 票です");
}

#[test]
fn ac_0013_21_votes() {
    is_unusable(&votes(3).replacen("vote: approve", "vote: yes", 1), "vote は approve（賛成）か reject（反対）です");
    is_unusable(&votes(3).replace("票の理由2", "\"\""), "reason（票の理由）が空です");
    is_unusable(&votes(3).replace("panelist: p2", "panelist: \"\""), "");
}

#[test]
fn ac_0013_22_majority() {
    let c = entrusted(&with_out_of_field());
    assert_eq!(c.panel("field", &c.votes("field", 2)).code, 0);
    let record = vote_record(&c, "field");
    println!("実際: 合議={record:?}");
    assert_eq!(record.result, "approved");
    assert!(c.0.read(FIELD_RECORD).contains("by: ai-panel\n"));
}

#[test]
fn ac_0013_23_majority() {
    let c = entrusted(&full_project());
    let input = votes(1).replace("Medium: 直す点2", "Medium: 決済の扱い");
    let output = c.panel("field", &input);
    println!("実際: {output:?}");
    assert_eq!(output.code, 1);
    assert!(output.stdout.starts_with("field は、AI の合議で通りませんでした（賛成 1 票・反対 2 票。1 回目）\n"));
    for shown in ["票の理由1", "票の理由2", "決済の扱い"] {
        assert!(output.stdout.contains(shown), "{shown}");
    }
    assert!(!output.stdout.contains("票の理由0"));
    assert_eq!(vote_record(&c, "field").result, "rejected");
    assert!(!c.exists(FIELD_RECORD));
}

#[test]
fn ac_0013_24_majority() {
    let c = entrusted(&full_project().with("spec/harness.yaml", SOLO));
    c.confirmed(&["field", "strategy"]);
    c.reviewed("model", "");
    assert_eq!(c.with(|p| p.method(&bundle("model"))), sdh::confirmation::domain::solo::Method::Solo);
    assert_eq!(c.panel("model", &c.votes("model", 2)).code, 0);
    assert!(c.0.read("spec/approvals/model.yaml").contains("kind: approval\n"));
    assert!(!c.exists("spec/examinations/model.yaml"));
}

#[test]
fn ac_0013_25_majority() {
    let c = entrusted(&full_project());
    c.panel("field", &votes(2));
    let written = c.0.read("spec/panels/field.yaml");
    println!("実際: spec/panels/field.yaml={written}");
    assert_eq!(top_keys(&written), ["format", "bundle", "story", "delegation", "round", "result", "at", "tool_version", "files", "votes"]);
    let head = "format: sdh/panel@1\nbundle: field\nstory: STORY-0001\ndelegation: \"2026-01-02T00:00:00Z\"\nround: 1\nresult: approved\n";
    assert!(written.starts_with(head));
    assert_eq!((written.matches("panelist: ").count(), written.matches("concerns:").count()), (3, 1));
}

#[test]
fn ac_0013_26_items() {
    let c = entrusted(&with_out_of_field());
    let before = c.records();
    let output = c.panel("field", &votes(3));
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("残っている要判断事項のうち、そのままでよいとする理由が items に無いものがあります"));
    assert!(output.stdout.contains("F6:field-out"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_27_items() {
    let c = entrusted(&with_out_of_field());
    let input = votes(3) + "items:\n  - { key: \"F6:field-out\", reason: 決済は別の案件で検査する }\n";
    assert_eq!(c.panel("field", &input).code, 0);
    let entries = c.files().resolutions(&bundle("field")).unwrap().entries;
    println!("実際: 対処={entries:?}");
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    let got = [&entry.key, &entry.how, &entry.note, &entry.by, &entry.via].map(String::as_str);
    assert_eq!(got, ["F6:field-out", "accepted", "決済は別の案件で検査する", "ai-panel", "panel"]);
}

#[test]
fn ac_0013_28_items() {
    let c = entrusted(&with_out_of_field());
    c.settle(&["field"]);
    assert_eq!(c.panel("field", &(votes(3) + "items: []\n")).code, 0);
    assert!(c.exists(FIELD_RECORD));
}

#[test]
fn ac_0013_29_items() {
    let c = entrusted(&with_out_of_field());
    let output = c.panel("field", &votes(1));
    assert!(output.code == 1 && !(output.stdout + &output.stderr).contains("items"));
    assert_eq!(vote_record(&c, "field").result, "rejected");
}

/// 反対多数の票で、合議に count 回かける。
fn rejected(c: &Confirming, count: i64) {
    for round in 1..=count {
        assert_eq!(c.panel("field", &votes(1)).code, 1);
        let record = vote_record(c, "field");
        println!("実際: round={}", record.round);
        assert_eq!(record.round, round);
    }
}

const STOPPED: &str = "field は、AI の合議で 3 回続けて通りませんでした。直し続けずに、人に確認してもらいます";

#[test]
fn ac_0013_30_stop() {
    let c = entrusted(&full_project());
    rejected(&c, 3);
    let before = c.records();
    let output = c.panel("field", &votes(3));
    assert!(output.code == 1 && output.stdout.contains(STOPPED));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_31_stop() {
    let c = entrusted(&full_project());
    rejected(&c, 2);
    assert_eq!(c.panel("field", &votes(3)).code, 0);
    assert_eq!(vote_record(&c, "field").round, 3);
    c.commit(FIELD, &(c.0.read(FIELD) + "# 変更\n"));
    c.panel("field", &votes(3));
    assert_eq!(vote_record(&c, "field").round, 1);
}

#[test]
fn ac_0013_32_stop() {
    let c = entrusted(&full_project());
    rejected(&c, 3);
    assert_eq!(delegate(&c, &["--revoke", "-y"], "").code, 0);
    assert_eq!(delegate(&c, &["--story", "STORY-0001", "-y"], "").code, 0);
    let output = c.panel("field", &votes(3));
    assert!(output.code == 1 && output.stdout.contains(STOPPED));
}

#[test]
fn ac_0013_40_stop() {
    let c = entrusted(&full_project());
    rejected(&c, 3);
    assert_eq!(c.run(AUTHOR, &["examine", "field", "-y"], "").code, 0);
    c.commit(FIELD, &(c.0.read(FIELD) + "# 変更\n"));
    assert_eq!(delegation(&c), DelegationState::Active);
    let output = c.panel("field", &votes(3));
    assert!(output.code == 1 && output.stdout.contains("3 回続けて通りませんでした"));
}

#[test]
fn ac_0013_37_guard() {
    let c = entrusted(&full_project().with("spec/harness.yaml", SOLO));
    c.confirmed(&["field", "strategy"]);
    c.reviewed("model", "");
    c.signed(SignoffKind::Examination, "model", AUTHOR, "2026-01-03T00:00:00Z");
    assert!(c.is_valid("model"));
    let before = c.records();
    let output = c.panel("model", &votes(3));
    assert!(output.code == 1 && output.stderr.contains(NOTHING_TO_REPEAT));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_38_guard() {
    let c = entrusted(&full_project());
    c.confirmed(&["field", "strategy"]);
    c.0.write(MODEL, c.0.read(MODEL) + "# コミットしていない変更\n");
    c.reviewed("model", "");
    assert!(c.0.git(&["status", "--porcelain", "--", MODEL]).contains(MODEL));
    assert_eq!(c.0.git(&["log", "-1", "--format=%ae", "--", MODEL]), AUTHOR);
    // 合議を実行する人の user.email も AUTHOR
    assert_eq!(c.panel("model", &votes(3)).code, 0);
    assert!(c.is_valid("model") && c.exists("spec/approvals/model.yaml"));
}

#[test]
fn ac_0013_39_guard() {
    let (failing, untraceable) = ("change:CHG-0001", "change:CHG-0002");
    let project = with_untraceable_change(full_project(), "CHG-0002").with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", ""));
    let c = entrusted(&project);
    for name in [failing, untraceable] {
        assert_eq!(c.reviewed(name, "").code, 0);
    }
    // 影響範囲をたどれない変更要求は、受領証が無くても通る
    let passed = c.panel(untraceable, &c.votes(untraceable, 3));
    assert!(passed.code == 0 && !(passed.stdout + &passed.stderr).contains("受領証"));
    assert!(c.exists("spec/approvals/change-CHG-0002.yaml"));
    c.receipt(&[("0001-01", "fail")], false);
    let before = c.records();
    let refused = c.panel(failing, &c.votes(failing, 3));
    assert!(refused.code == 1 && refused.stdout.contains("受領証で通っていないものがあります"));
    assert_eq!(c.records(), before);
}

/// 前のバージョンの 5 票（賛成派 2・中立 1・反対派 2）。concerns に指摘のレベルが無い。
fn five_votes(approvals: usize) -> String {
    let one = |(i, stance): (usize, &str)| {
        let vote = if i < approvals { "approve" } else { "reject" };
        format!("  - {{ panelist: p{i}, stance: {stance}, vote: {vote}, reason: 票の理由{i}, concerns: [直す点] }}\n")
    };
    format!("votes:\n{}", ["advocate", "advocate", "neutral", "skeptic", "skeptic"].into_iter().enumerate().map(one).collect::<String>())
}

#[test]
fn ac_0013_50_level() {
    let approving = votes(3).replacen("reason: 票の理由0", r#"reason: 票の理由0, concerns: [言い回しが長い, Mediumの期限が無い, "low: 表の順"]"#, 1);
    is_unusable(&approving, "concerns は、指摘のレベル（Critical・High・Medium・Low・None）で始めます");
    let only_low = votes(2).replace("Medium: 直す点2", "Low: 言い回しが長い");
    is_unusable(&only_low, "反対の票には、Medium 以上の concerns が 1 件以上要ります");
    let without = votes(2).replace(r#", concerns: ["Medium: 直す点2"]"#, "");
    is_unusable(&without, "反対の票には、Medium 以上の concerns が 1 件以上要ります");
}

#[test]
fn ac_0013_51_level() {
    let c = entrusted(&full_project());
    let input = votes(2)
        .replace(r#"["Medium: 直す点2"]"#, r#"["Medium：期限の数え方が無い", "None: 表の順"]"#)
        .replace("reason: 票の理由1", r#"reason: 票の理由1, concerns: ["Low: 言い回しが長い"]"#);
    let output = c.panel("field", &input);
    let record = vote_record(&c, "field");
    println!("実際: {output:?} 合議={record:?}");
    assert_eq!((output.code, record.result.as_str()), (0, "approved"));
    assert!(record.votes[0].concerns.is_empty());
    assert_eq!(record.votes[1].concerns, ["Low: 言い回しが長い"]);
    assert_eq!(record.votes[2].concerns, ["Medium：期限の数え方が無い", "None: 表の順"]);
}

#[test]
fn ac_0013_52_old_votes() {
    for (approvals, code) in [(3, 0), (2, 1)] {
        let c = entrusted(&full_project());
        let base = c.0.git(&["rev-parse", "HEAD"]);
        assert_eq!(c.panel("field", &votes(3)).code, 0);
        let written = c.0.read("spec/panels/field.yaml");
        let head = &written[..written.find("votes:\n").expect("votes が無い")];
        c.0.write("spec/panels/field.yaml", format!("{head}{}", five_votes(approvals)));
        c.commit_as(AUTHOR);
        let ci = run_sdh(c.0.path(), &["ci", "signoffs", "--base", &base], &[("GITHUB_ACTIONS", ""), ("GITHUB_EVENT_PATH", "")]);
        println!("実際: 賛成 {approvals} 票の sdh ci signoffs={ci:?}");
        assert_eq!(ci.code, code);
        if code == 1 {
            assert!((ci.stdout + &ci.stderr).contains("賛成が 2 票で、過半数になっていません"));
        }
    }
}

const BROKEN_CONCERNS: &str = "      concerns:\n          - 'a を直す\nb: c'\n";

#[test]
fn ac_0013_41_multiline() {
    let c = entrusted(&with_out_of_field());
    let first = votes(3).replace("reason: 票の理由0", r#"reason: "直す点が 2 つある\nどちらも軽い", concerns: ["Low: a を直す\nb: c", "None: d を直す\n"]"#);
    let input = first + "items:\n  - { key: \"F6:field-out\", reason: \"外でよい\\n次に見直す\" }\n";
    let base = c.0.git(&["rev-parse", "HEAD"]);
    c.commit_as(AUTHOR);
    assert_eq!(c.panel("field", &input).code, 0);
    c.commit_as(AUTHOR);
    let vote = &vote_record(&c, "field").votes[0];
    let note = &c.files().resolutions(&bundle("field")).unwrap().entries[0].note;
    println!("実際: 理由={:?} concerns={:?} 対処の理由={note:?}", vote.reason, vote.concerns);
    assert_eq!(vote.reason, "直す点が 2 つある\nどちらも軽い");
    assert_eq!(vote.concerns, ["Low: a を直す\nb: c", "None: d を直す\n"]);
    assert_eq!(note, "外でよい\n次に見直す");
    let ci = run_sdh(c.0.path(), &["ci", "signoffs", "--base", &base], &[("GITHUB_ACTIONS", ""), ("GITHUB_EVENT_PATH", "")]);
    println!("実際: sdh ci signoffs={ci:?}");
    assert_eq!(ci.code, 0);
}

#[test]
fn ac_0013_42_multiline_stop() {
    let c = entrusted(&full_project());
    let input = votes(1).replace(r#""Medium: 直す点2""#, r#""Medium: a を直す\nb: c""#);
    for round in 1..=3 {
        assert_eq!(c.panel("field", &input).code, 1);
        assert_eq!(vote_record(&c, "field").round, round);
    }
    let before = c.records();
    let output = c.panel("field", &input);
    assert!(output.code == 1 && output.stdout.contains(STOPPED));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0013_43_old_unreadable() {
    let c = entrusted(&full_project());
    rejected(&c, 2);
    let written = c.0.read("spec/panels/field.yaml");
    let broken = written.replacen("      reason: 票の理由0\n", &format!("      reason: 票の理由0\n{BROKEN_CONCERNS}"), 1);
    assert_ne!(broken, written);
    c.0.write("spec/panels/field.yaml", broken);
    println!("実際: 前の合議の記録={:?}", c.files().panel(&bundle("field")));
    assert!(c.files().panel(&bundle("field")).is_err());
    rejected(&c, 1);
}

#[test]
fn ac_0013_44_planned() {
    let before = entrusted(&with_purchase(ordering()));
    before.confirmed(&["field"]);
    assert_eq!(deferred(&report_of(before.0.path())).len(), 1);
    assert_eq!(before.panel("strategy", &before.votes("strategy", 3)).code, 0);
    assert!(before.is_valid("strategy"));

    let after = entrusted(&with_coupon(ordering()));
    confirm_to_feature(&after);
    after.commit_as(AUTHOR);
    after.receipt(&[("0001-01", "pass")], false);
    assert_eq!(after.reviewed("verify", "").code, 0);
    let refused = after.panel("verify", &after.votes("verify", 3));
    assert_eq!(refused.code, 1);
    assert!(refused.stdout.contains("verify に関わるエラーが 1 件あります") && refused.stdout.contains("MODEL-CODE-NAME") && refused.stdout.contains("Coupon"));
    assert!(!after.exists("spec/panels/verify.yaml"));
}

/// ストーリーの ID が ids だけの、委任していない案件。
fn with_stories(ids: &[&str]) -> Confirming {
    let mut project = full_project();
    project.remove("spec/stories/STORY-0001.yaml");
    let named = |p: SpecProject, id: &&str| {
        let text = format!("format: sdh/story@1\nid: {id}\ntitle: 延滞\nas: 司書\nwant: 一覧で見たい\nso_that: 漏れを防げる\n");
        p.with(&format!("spec/stories/{id}.yaml"), &text)
    };
    Confirming::new(&ids.iter().fold(project, named))
}

#[test]
fn ac_0013_45_shortid() {
    for (change, sentence) in [(&[][..], "ストーリー STORY-0001-LIST："), (&["--change"], "ストーリー STORY-0001-LIST の変更要求")] {
        let c = with_stories(&["STORY-0001-LIST"]);
        let output = delegate(&c, &[&["--story", "STORY-0001", "-y"], change].concat(), "");
        assert_eq!(output.code, 0);
        assert!(output.stdout.contains("ストーリー STORY-0001-LIST：") && output.stdout.contains(sentence));
        let added: Vec<_> = delegations(&c).delegations.into_iter().map(|d| d.story).collect();
        assert_eq!(added, ["STORY-0001-LIST"]);
    }
    let c = with_stories(&["STORY-0001-LIST"]);
    let unknown = delegate(&c, &["--story", "STORY-0001-OTHER", "-y"], "");
    assert!(unknown.code == 2 && unknown.stderr.contains("ストーリー STORY-0001-OTHER はありません（spec/stories/）"));
    assert!(!c.exists(DELEGATIONS));
}

#[test]
fn ac_0013_46_shortid_exact() {
    let exact = with_stories(&["STORY-0001", "STORY-0001-LIST"]);
    assert_eq!(delegate(&exact, &["--story", "STORY-0001", "-y"], "").code, 0);
    let added: Vec<_> = delegations(&exact).delegations.into_iter().map(|d| d.story).collect();
    assert_eq!(added, ["STORY-0001"]);

    let several = with_stories(&["STORY-0001-LIST", "STORY-0001-EXPORT"]);
    let refused = delegate(&several, &["--story", "STORY-0001", "-y"], "");
    let reason = "番号 STORY-0001 のストーリーが 2 つ以上あります（STORY-0001-EXPORT・STORY-0001-LIST）。キーワードまで付けて指定してください";
    assert!(refused.code == 2 && refused.stderr.contains(reason));
    assert!(!several.exists(DELEGATIONS));
}

#[test]
fn ac_0013_47_markers() {
    const PANEL: &str = "spec/panels/field.yaml";
    let c = entrusted(&full_project());
    let text = "<<<<<<< HEAD\nround: 2\n=======\nround: 1\n>>>>>>> other\n";
    c.commit(PANEL, text);
    let output = c.panel("field", &c.votes("field", 3));
    assert!(output.code == 1 && output.stdout.contains("続けて通らなかった回数が分かりません"));
    assert!(output.stdout.contains("マージの前のコミットから合議の記録を戻してもらってください"));
    assert_eq!(c.0.read(PANEL), text);
    assert!(!c.exists(FIELD_RECORD));
}

#[test]
fn ac_0013_48_merging() {
    let c = entrusted(&full_project());
    let change = |path: &'static str| {
        move |w: &super::support::Workspace| {
            w.write(path, "");
        }
    };
    merging::diverged(&c.0, &change("a"), &change("b"));
    merging::start_merge(&c.0);
    let before = c.records();
    for heads in [1, 2] {
        if heads == 2 {
            merging::add_second_head(&c.0);
        }
        let output = c.panel("field", &c.votes("field", 3));
        assert!(output.code == 1 && output.stderr.contains("先にマージをコミットしてください"));
        assert_eq!(c.records(), before);
    }
}

#[test]
fn ac_0013_49_revoke_unmarked() {
    let c = Confirming::new(&full_project());
    let given = ["2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"].map(|at| Delegation::new("STORY-0001", false, AUTHOR, at));
    crate::support::merging::write_delegations(&c.0, &given);
    c.commit_as(AUTHOR);
    assert_eq!(c.run(AUTHOR, &["delegate", "--revoke", "-y"], "").code, 0);
    let found = crate::support::merging::delegated(&c.0);
    assert_eq!(found[0], given[0]);
    assert!(!found[1].revoked_at.is_empty());
}
