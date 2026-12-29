//! 承諾で終わる委任の、履歴の検査。期限は今の時刻と比べるので、日時は、今の時刻から数える。

use std::sync::OnceLock;

use chrono::{DateTime, Duration, SecondsFormat, Utc};

use sdh::confirmation::domain::delegation::{CompletedBundle, Delegation};

use super::*;
use crate::support::merging;

const DELEGATIONS: &str = "spec/delegations.yaml";
const FEATURE_RECORD: &str = "spec/approvals/feature.yaml";
const VERIFY_RECORD: &str = "spec/approvals/verify.yaml";
const VERIFY_PANEL: &str = "spec/panels/verify.yaml";
/// 任せた人。もう 1 人は AUTHOR。
const OWNER: &str = APPROVER;

/// テストを始めた時刻から days 日前の日時。同じ days なら、いつ呼んでも同じ。
fn ago(days: i64) -> String {
    static NOW: OnceLock<DateTime<Utc>> = OnceLock::new();
    (*NOW.get_or_init(Utc::now) - Duration::days(days)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 30 日前に任せた、印のある委任。
fn marked() -> Delegation {
    unmarked().until_completed()
}

fn unmarked() -> Delegation {
    Delegation::new("STORY-0001", false, OWNER, &ago(30))
}

fn started(delegation: &Delegation, days: i64) -> Delegation {
    Delegation { confirmed_at: ago(days), ..delegation.clone() }
}

fn completed(delegation: &Delegation, days: i64) -> Delegation {
    let completed = vec![CompletedBundle { bundle: "verify".into(), at: ago(10) }];
    Delegation { completed_at: ago(days), completed, ..delegation.clone() }
}

fn revoked(delegation: &Delegation, days: i64) -> Delegation {
    Delegation { revoked_at: ago(days), ..delegation.clone() }
}

fn put(c: &Confirming, delegations: &[Delegation], committer: &str) {
    merging::write_delegations(&c.0, delegations);
    c.commit_as(committer);
}

/// 委任をコミットし、verify まで進んだ案件。
fn before_verify(delegation: &Delegation) -> Confirming {
    let c = Confirming::new(&full_project());
    put(&c, std::slice::from_ref(delegation), OWNER);
    c.confirmed(&["field", "strategy", "model", "feature"]).receipt(&[("0001-01", "pass")], false);
    c.commit_as(OWNER);
    assert_eq!(c.reviewed("verify", "").code, 0);
    c
}

/// verify の合議が days 日前に通った案件。記録はコミットしていない。委任は given のとおりに戻す。
fn passed(given: &Delegation, days: i64) -> Confirming {
    let c = before_verify(given);
    assert_eq!(c.panel("verify", &c.votes("verify", 5)).code, 0);
    date_verify(&c, days);
    merging::write_delegations(&c.0, std::slice::from_ref(given));
    c
}

fn date_verify(c: &Confirming, days: i64) {
    for file in [VERIFY_PANEL, VERIFY_RECORD] {
        c.date(file, &ago(days));
    }
}

/// feature を変えて、合議で確認し直す。
fn feature_again(c: &Confirming) {
    c.replace("spec/features/FEAT-0001.yaml", "given: g", "given: 変えた");
    c.commit_as(OWNER);
    assert_eq!(c.reviewed("feature", "").code, 0);
    assert_eq!(c.panel("feature", &c.votes("feature", 5)).code, 0);
}

fn run(c: &Confirming) -> Output {
    ci(&c.0, &[])
}

#[test]
fn ac_0016_33_marked() {
    let again = |last: &dyn Fn(&Delegation) -> Delegation| {
        let given = marked();
        let c = passed(&given, 10);
        put(&c, &[started(&given, 10)], OWNER);
        feature_again(&c);
        put(&c, &[last(&given)], OWNER);
        c
    };
    let c = again(&|given| started(given, 10));
    c.receipt(&[("0001-01", "pass")], false);
    assert_eq!(c.reviewed("verify", "").code, 0);
    assert_eq!(c.panel("verify", &c.votes("verify", 5)).code, 0);
    c.commit_as(OWNER);
    assert_accepted(&run(&c));
    // feature を変えたので、verify の記録が有効でない誤りも出る
    for (output, want) in [(run(&again(&|given| started(given, 20))), "が過ぎた後の記録です"), (run(&again(&|given| completed(&started(given, 10), 1))), "承諾")] {
        let line = output.stdout.lines().find(|line| line.contains(FEATURE_RECORD)).unwrap();
        assert!(output.code == 1 && line.contains(want), "{want}");
    }
}

#[test]
fn ac_0016_34_completed_by() {
    let by = |committer: &str| {
        let given = marked();
        let c = passed(&given, 10);
        put(&c, &[started(&given, 10)], OWNER);
        put(&c, &[completed(&started(&given, 10), 1)], committer);
        run(&c)
    };
    assert_accepted(&by(OWNER));
    assert_rejected(&by(AUTHOR), &[(DELEGATIONS, "承諾（completed_at）を、任せた人（reviewer@example.com）と違う人（dev@example.com）がコミットしています")]);
}

#[test]
fn ac_0016_35_rewound() {
    let waiting = started(&marked(), 10);
    let accepted = completed(&waiting, 5);
    let without_mark = Delegation { until: String::new(), ..waiting.clone() };
    let cases = [
        (waiting.clone(), vec![Delegation { confirmed_at: String::new(), ..waiting.clone() }], "confirmed_at"),
        (waiting.clone(), vec![started(&waiting, 8)], "confirmed_at"),
        (accepted.clone(), vec![Delegation { completed_at: String::new(), completed: vec![], ..accepted }], "completed_at"),
        (revoked(&waiting, 5), vec![waiting.clone()], "revoked_at"),
        (waiting.clone(), vec![without_mark], "until"),
        (unmarked(), vec![marked()], "until"),
        (waiting, vec![], "削除されています"),
    ];
    for (before, after, item) in cases {
        let c = Confirming::new(&full_project());
        let label = format!("委任（ストーリー STORY-0001・{}）", before.at);
        let after: Vec<Delegation> = after.into_iter().map(|d| Delegation { at: before.at.clone(), ..d }).collect();
        if before.until.is_empty() {
            // 印の無い委任は、後から verify を確認すると使い終わる
            c.signed(SignoffKind::Approval, "verify", OWNER, &ago(20));
        }
        put(&c, &[before], OWNER);
        put(&c, &after, OWNER);
        let output = run(&c);
        assert!(output.code == 1 && output.stdout.contains(&label) && output.stdout.contains(item), "{item}");
    }
}

/// 任せた人を書き換えて承諾しても、種類を書き換えて期限の始まりの検査を外しても見つける。
#[test]
fn a_rewritten_owner_or_cycle_is_found() {
    let waiting = started(&marked(), 10);
    let by_other = Delegation { by: AUTHOR.into(), ..completed(&waiting, 5) };
    let of_change = Delegation { cycle: "change".into(), ..waiting.clone() };
    for (after, committer, item) in [(by_other, AUTHOR, "任せた人（by）が、最初のコミット"), (of_change, OWNER, "種類（cycle）が、最初のコミット")] {
        let c = Confirming::new(&full_project());
        put(&c, std::slice::from_ref(&waiting), OWNER);
        put(&c, &[after], committer);
        assert_rejected(&run(&c), &[(DELEGATIONS, item)]);
    }
    let c = Confirming::new(&full_project());
    put(&c, &[waiting], AUTHOR);
    assert_rejected(&run(&c), &[(DELEGATIONS, "と違う人（dev@example.com）が最初にコミットしています")]);
}

const START: &str = "期限の始まり（confirmed_at";

#[test]
fn ac_0016_36_missing_start() {
    let given = marked();
    let rejected = |c: &Confirming| assert_rejected(&run(c), &[(DELEGATIONS, START)]);
    let c = passed(&given, 10);
    c.commit_as(OWNER);
    rejected(&c);

    let c = passed(&given, 10);
    put(&c, &[started(&given, 8)], OWNER);
    rejected(&c);

    // 2 回目の合議の日時に合わせても、1 回目より遅い
    let c = passed(&given, 10);
    c.commit_as(OWNER);
    date_verify(&c, 6);
    let second = Delegation { confirmed_at: c.0.read(VERIFY_PANEL).lines().find_map(|l| l.strip_prefix("at: ")).unwrap().trim_matches('"').into(), ..given.clone() };
    put(&c, &[second], OWNER);
    rejected(&c);

    let c = passed(&unmarked(), 10);
    c.commit_as(OWNER);
    assert_accepted(&run(&c));

    let c = before_verify(&given);
    assert_eq!(c.panel("verify", &votes(1)).code, 1);
    c.commit_as(OWNER);
    assert!(c.0.read(VERIFY_PANEL).contains("result: rejected"));
    assert_accepted(&run(&c));
}

#[test]
fn ac_0016_37_merged_earlier() {
    let given = marked();
    let c = Confirming::new(&full_project());
    put(&c, std::slice::from_ref(&given), OWNER);
    let [early, late] = [5, 3].map(|days| started(&given, days));
    merging::diverged(&c.0, &|w| merging::write_delegations(w, std::slice::from_ref(&late)), &|w| merging::write_delegations(w, std::slice::from_ref(&early)));
    merging::start_merge(&c.0);
    put(&c, &[early], OWNER);
    assert_accepted(&run(&c));
}

#[test]
fn ac_0016_38_start_after_person() {
    let given = marked();
    let c = passed(&given, 10);
    c.commit_as(OWNER);
    commit_record(&c, SignoffKind::Approval, "verify", OWNER, OWNER);
    assert_rejected(&run(&c), &[(DELEGATIONS, START)]);

    let c = passed(&given, 10);
    c.commit_as(OWNER);
    put(&c, &[given, Delegation::new("STORY-0002", false, OWNER, &ago(1)).until_completed()], OWNER);
    assert_rejected(&ci(&c.0, &["--base", "HEAD~1"]), &[(DELEGATIONS, START)]);
}

#[test]
fn ac_0016_39_anyone() {
    let given = marked();
    for changed in [started(&given, 5), revoked(&given, 5)] {
        let c = Confirming::new(&full_project());
        put(&c, std::slice::from_ref(&given), OWNER);
        put(&c, &[changed], AUTHOR);
        assert_accepted(&run(&c));
    }
}
