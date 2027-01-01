//! FEAT-0028-COMPLETE の受入テスト：AI に任せた作業の承諾。
//! 期限は今の時刻と比べるので、期限の始まりは、今の時刻から数えた日時にする。

use std::sync::OnceLock;

use chrono::{DateTime, Duration, SecondsFormat, Utc};

use sdh::confirmation::domain::delegation::{Delegation, DelegationState};
use sdh::confirmation::infrastructure::human_terminal::decide;
use sdh::confirmation::presentation::console::Console;
use sdh::foundation::domain::date::parse_rfc3339;

use super::feat_0012_signoff::receipt::with_untraceable_change;
use super::support::confirming::*;
use super::support::merging;
use super::support::spec_project::SpecProject;
use super::support::{Output, enter, repo_file};

const DELEGATIONS: &str = "spec/delegations.yaml";
const VERIFY_APPROVAL: &str = "spec/approvals/verify.yaml";
const VERIFY_PANEL: &str = "spec/panels/verify.yaml";
const EARLIER: [&str; 4] = ["field", "strategy", "model", "feature"];
const ALL_DONE: &str = "すべての工程が確認済みです";
const HUMAN_NEXT: &str = "次にすること：人の承諾";
/// 案件を書いた人が A、もう 1 人が B。
const A: &str = AUTHOR;
const B: &str = APPROVER;
const S1: &str = "STORY-0001";
const S2: &str = "STORY-0002";
const S3: &str = "STORY-0003";

/// テストを始めた時刻から days 日前の日時。同じ days なら、いつ呼んでも同じ。
pub(super) fn ago(days: i64) -> String {
    static NOW: OnceLock<DateTime<Utc>> = OnceLock::new();
    (*NOW.get_or_init(Utc::now) - Duration::days(days)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// 印のある委任。days 日前に任せた。
pub(super) fn marked(story: &str, by: &str, days: i64) -> Delegation {
    Delegation::new(story, false, by, &ago(days)).until_completed()
}

/// 期限が days 日前に始まった委任。
pub(super) fn started(delegation: Delegation, days: i64) -> Delegation {
    Delegation { confirmed_at: ago(days), ..delegation }
}

/// 承諾待ちの委任。
pub(super) fn awaiting(story: &str, by: &str) -> Delegation {
    started(marked(story, by, 20), 3)
}

/// 期限が過ぎた委任。
fn expired(story: &str, by: &str) -> Delegation {
    started(marked(story, by, 30), 15)
}

fn of_change(delegation: Delegation) -> Delegation {
    Delegation { cycle: "change".into(), ..delegation }
}

/// ストーリーが 3 件ある案件。
fn project() -> SpecProject {
    let story = |id: &str| format!("format: sdh/story@1\nid: {id}\ntitle: t\nas: 司書\nwant: 一覧で見たい\nso_that: 漏れを防げる\n");
    let project = full_project();
    project.with("spec/stories/STORY-0002.yaml", &story(S2)).with("spec/stories/STORY-0003.yaml", &story(S3))
}

/// 委任だけがある案件。委任はコミットしてある。
fn with(delegations: &[Delegation]) -> Confirming {
    of(&project(), delegations)
}

fn of(project: &SpecProject, delegations: &[Delegation]) -> Confirming {
    let c = Confirming::new(project);
    put(&c, delegations);
    c
}

fn put(c: &Confirming, delegations: &[Delegation]) {
    merging::write_delegations(&c.0, delegations);
    c.commit_as(A);
}

/// すべての工程が確認済みで、受領証と AI レビューの記録も今の内容のものである案件にする。
fn verified(c: &Confirming) -> &Confirming {
    c.confirmed(&EARLIER).receipt(&[("0001-01", "pass")], false);
    assert_eq!(c.reviewed("verify", "").code, 0);
    c.signed(own_kind("verify"), "verify", B, "2026-01-01T05:00:00Z");
    c
}

/// 承諾できる案件。
pub(super) fn acceptable(delegations: &[Delegation]) -> Confirming {
    let c = with(delegations);
    verified(&c);
    c
}

/// verify を合議にかけられる案件。
fn before_verify(project: &SpecProject, delegations: &[Delegation]) -> Confirming {
    let c = of(project, delegations);
    c.confirmed(&EARLIER).receipt(&[("0001-01", "pass")], false);
    assert_eq!(c.reviewed("verify", "").code, 0);
    c
}

fn pass(c: &Confirming, name: &str) -> Output {
    c.panel(name, &c.votes(name, 3))
}

fn delegations(c: &Confirming) -> Vec<Delegation> {
    merging::delegated(&c.0)
}

fn delegate(c: &Confirming, who: &str, args: &[&str], answer: &str) -> Output {
    c.run(who, &[&["delegate"], args].concat(), answer)
}

fn complete(c: &Confirming, who: &str, answer: &str) -> Output {
    c.run(who, &["complete"], answer)
}

/// who が実行した sdh status。
fn status(c: &Confirming, who: &str) -> String {
    c.0.git(&["config", "user.email", who]);
    let output = enter(&["status", "--root", c.0.path().to_str().unwrap()], "");
    println!("実際: sdh status\n{}{}", output.stdout, output.stderr);
    assert_eq!(output.code, 0);
    output.stdout
}

/// 記録の at。
fn at_of(c: &Confirming, file: &str) -> String {
    let text = c.0.read(file);
    let at = text.lines().find_map(|line| line.strip_prefix("at: ")).unwrap().trim_matches('"').to_string();
    println!("実際: {file} の at={at}");
    at
}

/// feature の内容を変えて失効させ、コミットする。
fn change_feature(c: &Confirming) {
    c.replace(FEATURE, "given: g", "given: 変えた");
    c.commit_as(A);
}

/// 変えた feature を確認し直せるように、AI レビューの記録を書き直す。
fn review_feature(c: &Confirming) {
    assert_eq!(c.reviewed("feature", "").code, 0);
}

/// 期限の日時の文。
fn deadline(delegation: &Delegation) -> String {
    let at = parse_rfc3339(&delegation.confirmed_at).unwrap() + Duration::days(14);
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[test]
fn ac_0028_01_mark() {
    let project = full_project().replacing("spec/stories/STORY-0001.yaml", "id: STORY-0001\n", "id: STORY-0001-LIST\n");
    for args in [&["--story", "STORY-0001-LIST", "-y"][..], &["--story", "STORY-0001-LIST", "--change", "-y"]] {
        let c = Confirming::new(&project);
        let output = delegate(&c, A, args, "");
        assert!(output.code == 0 && output.stdout.contains("sdh complete") && output.stdout.contains("14 日"));
        let written = c.0.read(DELEGATIONS);
        println!("実際: {written}");
        assert!(written.contains("until: completed\n"));
        for absent in ["confirmed_at", "completed_at", "completed:", "revoked_at"] {
            assert!(!written.contains(absent), "{absent}");
        }
    }
}

const LEAVES: &str = "承諾しないまま終えます";
const CONTINUES: &str = "作業の続きとして任せます";

#[test]
fn ac_0028_02_other_work() {
    let c = acceptable(&[expired(S1, A), awaiting(S1, A)]);
    let before = c.records();
    let no = delegate(&c, A, &["--story", S2], "n\n");
    assert!(no.code == 1 && no.stdout.contains(LEAVES) && no.stdout.contains("sdh complete で承諾してください"));
    assert_eq!(c.records(), before);
    let yes = delegate(&c, A, &["--story", S2], "y\n");
    assert!(yes.code == 0 && yes.stdout.contains(LEAVES) && yes.stdout.contains(S1));
    let found = delegations(&c);
    assert!(found.len() == 3 && !found[0].revoked_at.is_empty() && found[0].revoked_at == found[1].revoked_at);
    assert!(found[2].story == S2 && found[2].revoked_at.is_empty());
    let nothing = complete(&c, A, "y\n");
    assert!(nothing.code == 1 && nothing.stderr.contains(NOTHING));
}

#[test]
fn ac_0028_03_same_work() {
    let same = with(&[expired(S1, A)]);
    let output = delegate(&same, A, &["--story", S1, "-y"], "");
    assert!(output.code == 0 && output.stdout.contains(CONTINUES));
    let found = delegations(&same);
    assert!(found.len() == 2 && found[0].revoked_at.is_empty());
    let other = with(&[expired(S1, A)]);
    let output = delegate(&other, A, &["--story", S1, "--change", "-y"], "");
    assert!(output.code == 0 && output.stdout.contains(LEAVES));
    let found = delegations(&other);
    assert!(found.len() == 2 && !found[0].revoked_at.is_empty());
}

#[test]
fn ac_0028_04_others() {
    let c = with(&[awaiting(S1, A), awaiting(S2, B)]);
    let before = delegations(&c);
    assert_eq!(delegate(&c, A, &["--story", S3, "-y"], "").code, 0);
    let found = delegations(&c);
    assert!(!found[0].revoked_at.is_empty() && found[1] == before[1]);
    assert!(found.len() == 3 && found[2].story == S3);
}

#[test]
fn ac_0028_05_revoke() {
    let revoked = |given: &[Delegation]| {
        let c = with(given);
        let output = delegate(&c, A, &["--revoke", "-y"], "");
        (output, delegations(&c).iter().map(|d| !d.revoked_at.is_empty()).collect::<Vec<_>>())
    };
    for given in [[expired(S1, A), awaiting(S1, A)], [expired(S1, A), expired(S1, A)]] {
        let (output, found) = revoked(&given);
        assert_eq!((output.code, found), (0, vec![true, true]));
    }
    let (output, found) = revoked(&[awaiting(S1, A), awaiting(S2, B)]);
    assert_eq!((output.code, found), (0, vec![true, false]));
    let (output, found) = revoked(&[awaiting(S2, B)]);
    assert_eq!((output.code, output.stderr.trim_end(), found), (1, "今、AI に任せている作業はありません", vec![false]));
}

/// ストーリー STORY-0001 の変更要求が 2 つある案件。影響範囲をたどれないので、受領証は要らない。
fn two_changes() -> SpecProject {
    with_untraceable_change(project(), "CHG-0001").with("spec/changes/CHG-0002.yaml", &change("CHG-0002", "aside", "story: STORY-0001\n"))
}

/// 変更要求を合議で通す。
fn pass_change(c: &Confirming, id: &str) -> Output {
    let name = format!("change:{id}");
    assert_eq!(c.reviewed(&name, "").code, 0);
    let output = pass(c, &name);
    assert_eq!(output.code, 0);
    output
}

#[test]
fn ac_0028_06_start() {
    let c = before_verify(&project(), &[marked(S1, A, 5)]);
    assert_eq!(pass(&c, "verify").code, 0);
    assert_eq!(delegations(&c)[0].confirmed_at, at_of(&c, VERIFY_APPROVAL));

    let c = before_verify(&project(), &[marked(S1, A, 5)]);
    assert_eq!(c.run(B, &["approve", "verify", "-y"], &reasons()).code, 0);
    assert_eq!(delegations(&c)[0].confirmed_at, at_of(&c, VERIFY_APPROVAL));

    let c = of(&two_changes(), &[of_change(marked(S1, A, 5))]);
    pass_change(&c, "CHG-0001");
    assert_eq!(delegations(&c)[0].confirmed_at, at_of(&c, "spec/approvals/change-CHG-0001.yaml"));

    let c = with(&[marked(S1, A, 5)]);
    for name in EARLIER {
        if name == "model" || name == "feature" {
            assert_eq!(c.reviewed(name, "").code, 0);
        }
        assert_eq!(pass(&c, name).code, 0);
        assert_eq!(delegations(&c)[0].confirmed_at, "", "{name}");
    }
}

#[test]
fn ac_0028_07_keep() {
    let c = acceptable(&[awaiting(S1, A)]);
    let start = delegations(&c)[0].confirmed_at.clone();
    change_feature(&c);
    review_feature(&c);
    assert_eq!(pass(&c, "feature").code, 0);
    c.commit_as(A);
    c.receipt(&[("0001-01", "pass")], false);
    assert_eq!(c.reviewed("verify", "").code, 0);
    assert_eq!(pass(&c, "verify").code, 0);
    assert_eq!(delegations(&c)[0].confirmed_at, start);

    let c = acceptable(&[awaiting(S1, A)]);
    c.commit_as(A);
    let start = delegations(&c)[0].confirmed_at.clone();
    assert_eq!(c.run(B, &["undo", "-y"], "").code, 0);
    assert!(!c.exists(VERIFY_APPROVAL));
    assert_eq!(delegations(&c)[0].confirmed_at, start);
}

#[test]
fn ac_0028_08_expired() {
    let delegation = Delegation { confirmed_at: "2026-12-01T00:00:00Z".into(), ..Delegation::new(S1, false, A, "2026-11-01T00:00:00Z").until_completed() };
    let spec = project().spec();
    for (now, want) in [
        ("2026-12-15T00:00:00Z", DelegationState::Awaiting("2026-12-15T00:00:00Z".into())),
        ("2026-12-15T00:00:01Z", DelegationState::Expired("2026-12-15T00:00:00Z".into())),
    ] {
        let state = delegation.state(&spec, parse_rfc3339(now).unwrap(), &|_| None);
        println!("実際: {now} の状態={state:?}");
        assert_eq!(state, want);
    }
}

#[test]
fn ac_0028_09_panel() {
    for (days, code) in [(15, 1), (13, 0)] {
        let c = acceptable(&[started(marked(S1, A, 30), days)]);
        change_feature(&c);
        review_feature(&c);
        let before = c.records();
        c.0.write(".git/votes.yaml", c.votes("feature", 3));
        let from = c.0.join(".git/votes.yaml");
        let output = c.run(A, &["panel", "--from", from.to_str().unwrap(), "--today", &ago(days)[..10], "feature"], "");
        assert_eq!(output.code, code);
        if code == 1 {
            assert!(output.stderr.contains("期限") && output.stderr.contains("過ぎています") && output.stderr.contains("sdh delegate"));
        }
        assert_eq!(c.records() == before, code == 1);
    }
}

#[test]
fn ac_0028_10_uncommitted() {
    let c = before_verify(&project(), &[]);
    merging::write_delegations(&c.0, &[marked(S1, A, 5)]);
    let before = c.records();
    let output = pass(&c, "verify");
    assert!(output.code == 1 && output.stderr.contains("コミットしていない変更があります"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0028_11_erased() {
    for (days, code) in [(3, 0), (15, 1)] {
        let c = before_verify(&project(), &[marked(S1, A, 30)]);
        assert_eq!(pass(&c, "verify").code, 0);
        c.0.git(&["checkout", "-q", "HEAD", "--", DELEGATIONS]);
        for file in [VERIFY_PANEL, VERIFY_APPROVAL] {
            c.date(file, &ago(days));
        }
        assert_eq!(delegations(&c)[0].confirmed_at, "");
        change_feature(&c);
        review_feature(&c);
        let before = c.records();
        let output = pass(&c, "feature");
        assert_eq!(output.code, code);
        if code == 0 {
            assert_eq!(delegations(&c)[0].confirmed_at, at_of(&c, VERIFY_PANEL));
        } else {
            assert!(output.stderr.contains("期限") && output.stderr.contains("過ぎています"));
            assert_eq!(c.records(), before);
        }
    }
}

#[test]
fn ac_0028_12_record() {
    let c = acceptable(&[awaiting(S1, A)]);
    let given = delegations(&c)[0].clone();
    let output = complete(&c, A, "y\n");
    let verify_at = at_of(&c, VERIFY_APPROVAL);
    assert_eq!(output.code, 0);
    for shown in [S1, given.at.as_str(), &verify_at, "verify", "コミットしてください"] {
        assert!(output.stdout.contains(shown), "{shown}");
    }
    let found = delegations(&c)[0].clone();
    assert!(!found.completed_at.is_empty() && found.completed.len() == 1);
    assert_eq!((found.completed[0].bundle.as_str(), &found.completed[0].at), ("verify", &verify_at));
    change_feature(&c);
    review_feature(&c);
    let refused = pass(&c, "feature");
    assert!(refused.code == 1 && refused.stderr.contains("AI に任されていません"));
}

#[test]
fn ac_0028_13_expired() {
    let c = acceptable(&[expired(S1, A)]);
    assert_eq!(complete(&c, A, "y\n").code, 0);
    assert!(!delegations(&c)[0].completed_at.is_empty());
    let c = acceptable(&[expired(S1, A)]);
    assert_eq!(delegate(&c, A, &["--story", S1, "-y"], "").code, 0);
    assert_eq!(complete(&c, A, "y\n").code, 0);
    let found = delegations(&c);
    assert!(found.len() == 2 && !found[0].completed_at.is_empty() && found[0].completed_at == found[1].completed_at);
}

const UNCHECKED: &str = "確認の後にコードが変わったかは調べていません";

#[test]
fn ac_0028_14_change() {
    for has_review in [false, true] {
        let c = of(&two_changes(), &[of_change(marked(S1, A, 5))]);
        if has_review {
            assert_eq!(c.reviewed("verify", "").code, 0);
        }
        pass_change(&c, "CHG-0001");
        let refused = complete(&c, A, "y\n");
        assert!(refused.code == 1 && refused.stdout.contains("change:CHG-0002") && !refused.stdout.contains("change:CHG-0001"));
        c.commit_as(A);
        pass_change(&c, "CHG-0002");
        let output = complete(&c, A, "y\n");
        assert_eq!((output.code, output.stdout.contains(UNCHECKED)), (0, !has_review));
        let found = delegations(&c)[0].completed.clone();
        let want = ["CHG-0001", "CHG-0002"].map(|id| (format!("change:{id}"), at_of(&c, &format!("spec/approvals/change-{id}.yaml"))));
        assert_eq!(found.into_iter().map(|c| (c.bundle, c.at)).collect::<Vec<_>>(), want);
    }
}

#[test]
fn ac_0028_15_old_change() {
    let old = Delegation { completed_at: ago(25), ..of_change(started(marked(S1, A, 30), 27)) };
    let c = of(&two_changes(), &[old, of_change(started(marked(S1, A, 10), 3))]);
    c.signed(own_kind("change:"), "change:CHG-0001", B, &ago(27));
    c.replace("spec/changes/CHG-0001.yaml", "title: t\n", "title: 変えた\n");
    c.signed(own_kind("change:"), "change:CHG-0002", B, &ago(3));
    assert!(!c.is_valid("change:CHG-0001") && c.is_valid("change:CHG-0002"));
    assert_eq!(complete(&c, A, "y\n").code, 0);
    let found = delegations(&c);
    assert_eq!(found[1].completed.iter().map(|c| c.bundle.as_str()).collect::<Vec<_>>(), ["change:CHG-0002"]);
    assert!(found[0].completed.is_empty());
}

#[test]
fn ac_0028_16_parallel() {
    let c = acceptable(&[awaiting(S1, A), awaiting(S2, A), awaiting(S3, B)]);
    let before = delegations(&c);
    let accepted = |c: &Confirming| delegations(c).iter().map(|d| !d.completed_at.is_empty()).collect::<Vec<_>>();
    assert_eq!(complete(&c, A, "y\n").code, 0);
    assert_eq!(accepted(&c), [false, true, false]);
    assert_eq!(complete(&c, A, "y\n").code, 0);
    assert_eq!(accepted(&c), [true, true, false]);
    assert_eq!(delegations(&c)[2], before[2]);
}

const NOTHING: &str = "承諾する作業はありません";

#[test]
fn ac_0028_17_nothing() {
    let unmarked = Delegation::new(S1, false, A, "2026-01-01T00:00:00Z");
    let cases = [
        vec![],
        vec![unmarked],
        vec![marked(S1, A, 5)],
        vec![Delegation { completed_at: ago(1), ..awaiting(S1, A) }],
        vec![Delegation { revoked_at: ago(1), ..awaiting(S1, A) }],
        vec![awaiting(S1, B)],
    ];
    for (i, given) in cases.into_iter().enumerate() {
        let c = with(&given);
        let before = c.records();
        let output = complete(&c, A, "y\n");
        assert!(output.code == 1 && output.stderr.contains(NOTHING), "{i}");
        assert_eq!(output.stderr.contains(B), i == 5, "{i}");
        assert_eq!(c.records(), before);
    }
}

#[test]
fn ac_0028_18_content() {
    type Break = fn(&Confirming);
    let change_code: Break = |c| c.commit("src/main/domain/a.go", "package domain\n");
    let cases: [(Break, &str); 5] = [
        (change_feature, "verify の確認が有効ではありません"),
        (change_code, "今のコミットのテストの受領証が無い"),
        (
            |c| {
                c.commit("src/main/domain/a.go", "package domain\n");
                c.receipt(&[("0001-01", "pass")], false);
            },
            "AI レビューの後に、内容が変わっています",
        ),
        (|c| assert_eq!(c.reviewed("verify", "{ level: Low, basis: confirmed, summary: 直す, resolution: open }").code, 1), "対処していない AI レビューの指摘が 1 件あります"),
        (|c| c.receipt(&[("0001-01", "fail")], false), "通っていない受入基準があります"),
    ];
    for (i, (break_it, want)) in cases.into_iter().enumerate() {
        let c = acceptable(&[awaiting(S1, A)]);
        c.commit_as(A);
        break_it(&c);
        let before = c.records();
        let output = complete(&c, A, "y\n");
        assert!(output.code == 1 && output.stdout.contains(want) && output.stdout.contains("次にすること："), "{i}");
        assert_eq!(c.records(), before);
        let shown = status(&c, A);
        assert!(!shown.contains("人の承諾") && !shown.contains(ALL_DONE), "{i}");
        if i == 0 {
            assert!(shown.contains("次にすること：feature の AI の合議"));
        } else {
            assert!(shown.contains(want) && shown.contains("sdh attest と sdh review をやり直す"), "{i}");
        }
        if i == 4 {
            assert!(output.stdout.contains("-0001-01") || output.stdout.contains("0001-01：fail"));
        }
    }
}

#[test]
fn ac_0028_19_terminal() {
    let c = acceptable(&[awaiting(S1, A)]);
    let before = c.records();
    let in_claude = || decide(&|name| (name == "CLAUDECODE").then(|| "1".into()), true);
    let not_terminal = || decide(&|_| None, false);
    for check in [&in_claude as &dyn Fn() -> Result<(), String>, &not_terminal] {
        let output = c.run_where(A, &["complete"], "y\n", check);
        assert!(output.code == 2 && output.stderr.contains("人の端末からしかできません"));
    }
    for extra in ["model", "--force"] {
        let output = c.run(A, &["complete", extra], "y\n");
        assert!(output.code == 2 && !output.stderr.is_empty(), "{extra}");
    }
    assert!(c.run(A, &["complete", "model"], "").stderr.contains("使い方: sdh complete"));
    merging::diverged(&c.0, &|w| assert!(w.write("a", "").join("a").exists()), &|w| assert!(w.write("b", "").join("b").exists()));
    merging::start_merge(&c.0);
    let output = complete(&c, A, "y\n");
    assert!(output.code == 1 && output.stderr.contains("git のマージの途中です"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0028_20_answer_no() {
    let c = acceptable(&[awaiting(S1, A)]);
    let before = c.records();
    let output = complete(&c, A, "n\n");
    assert!(output.code == 1 && output.stdout.contains("承諾しませんでした") && output.stdout.contains("足りない点を AI に伝えれば、同じ委任のまま直せます"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0028_21_awaiting() {
    for (given, is_expired) in [(awaiting(S1, A), false), (expired(S1, A), true)] {
        let c = acceptable(std::slice::from_ref(&given));
        let shown = status(&c, A);
        assert!(shown.contains(HUMAN_NEXT) && shown.contains("sdh complete") && !shown.contains(ALL_DONE));
        let entrusted = shown.lines().find(|line| line.starts_with("審査・承認の任せ方：")).unwrap();
        assert!(entrusted.contains(&deadline(&given)));
        assert_eq!((entrusted.contains("承諾待ち"), entrusted.contains("過ぎました")), (!is_expired, is_expired));
        assert_eq!(complete(&c, A, "y\n").code, 0);
        assert!(status(&c, A).contains(&format!("次にすること：{ALL_DONE}")));
    }
}

#[test]
fn ac_0028_22_rework() {
    for (given, is_expired) in [(awaiting(S1, A), false), (expired(S1, A), true)] {
        let c = acceptable(&[given]);
        change_feature(&c);
        let shown = status(&c, A);
        if is_expired {
            assert!(shown.contains("次にすること：feature の承認（sdh approve feature）") && shown.contains("sdh delegate --story STORY-0001"));
        } else {
            assert!(shown.contains("次にすること：feature の AI の合議"));
        }
    }
}

#[test]
fn ac_0028_23_others() {
    let shown = status(&acceptable(&[awaiting(S1, B)]), A);
    assert!(shown.contains(&format!("次にすること：{ALL_DONE}")));
    assert!(shown.contains("ほかの人の承諾待ち：ストーリー STORY-0001") && shown.contains(B));
}

const LEFT_BEHIND: &str = "合議に使えない委任：ストーリー STORY-0001";

#[test]
fn ac_0028_24_left_behind() {
    let c = acceptable(&[marked(S1, A, 20), started(marked(S2, A, 10), 3)]);
    let shown = status(&c, A);
    let line = shown.lines().find(|line| line.starts_with(LEFT_BEHIND)).unwrap();
    assert!(line.contains("先に sdh complete で、ストーリー STORY-0002 の作業を承諾してから") && line.contains("sdh delegate --story STORY-0001") && line.contains("承諾もできません"));
    assert_eq!(delegate(&c, A, &["--story", S1, "-y"], "").code, 0);
    assert!(!delegations(&c)[1].revoked_at.is_empty());
    let shown = status(&c, A);
    assert!(!shown.contains(LEFT_BEHIND) && shown.contains("に任されています（ストーリー STORY-0001"));
}

/// 文書の、見出し heading の節。次の同じ深さの見出しまで。
fn section(file: &str, heading: &str) -> String {
    let text = repo_file(file);
    let body = text.split_once(&format!("\n{heading}\n")).unwrap_or_else(|| panic!("{file} に「{heading}」が無い")).1;
    let level = heading.split(' ').next().unwrap();
    body.split(&format!("\n{level} ")).next().unwrap().to_string()
}

#[test]
fn ac_0028_26_docs() {
    const RUN: &str = "skills/sdh-run/SKILL.md";
    const TOOL: &str = "docs/04-tool.md";
    let ending = ["デモを見せ", "承諾待ち", "sdh complete", "14 日", "同じ委任のまま", "別の作業を頼まれた", "承諾をコミットした状態でマージするのを勧め"];
    let merged = ["委任が使えない", "別のストーリーのもの", "sdh delegate --story <自分のストーリー>"];
    let not_done = ["承諾するまで、作業が完了したと伝えません"];
    for (file, heading, wants) in [
        (RUN, "## 承諾待ちの間", &ending[..]),
        (TOOL, "### 承諾（complete）", &ending),
        (RUN, "## 手順", &not_done),
        (TOOL, "### 承諾（complete）", &not_done),
        (RUN, "## ほかのブランチをマージする", &merged),
        (TOOL, "## ほかのブランチをマージする", &merged),
    ] {
        let text = section(file, heading);
        for want in wants {
            println!("実際: {file} の「{heading}」に「{want}」がある={}", text.contains(want));
            assert!(text.contains(want), "{file}：{want}");
        }
    }
    let steps = section(RUN, "## 手順");
    let place = |want: &str| steps.find(want).unwrap_or_else(|| panic!("手順に「{want}」が無い"));
    println!("実際: お披露目={} 承諾を頼む={}", place("お披露目し"), place("人に承諾を頼みます"));
    assert!(place("お披露目し") < place("人に承諾を頼みます"));
}

#[test]
fn ac_0028_27_same_work_behind() {
    let c = with(&[awaiting(S1, A), awaiting(S2, B)]);
    let output = delegate(&c, A, &["--story", S1, "-y"], "");
    assert!(output.code == 0 && output.stdout.contains(CONTINUES) && output.stdout.contains("承諾待ちのまま変わりません"));
    let found = delegations(&c);
    assert!(found.len() == 3 && found[2].story == S1 && found.iter().all(|d| d.revoked_at.is_empty()));
}

#[test]
fn ac_0028_28_latest_ended() {
    let accepted = Delegation { completed_at: ago(1), ..awaiting(S2, A) };
    let revoked = Delegation { revoked_at: ago(1), ..marked(S2, B, 5) };
    for latest in [accepted, revoked] {
        let c = with(&[awaiting(S1, A), latest]);
        let output = delegate(&c, A, &["--story", S3, "-y"], "");
        assert!(output.code == 0 && output.stdout.contains(LEAVES) && output.stdout.contains(S1));
        let found = delegations(&c);
        assert!(found.len() == 3 && !found[0].revoked_at.is_empty() && found[2].story == S3);
    }
}

#[test]
fn ac_0028_29_only_others() {
    let c = with(&[awaiting(S2, B)]);
    let output = delegate(&c, A, &["--story", S3, "-y"], "");
    assert!(output.code == 0 && output.stdout.contains("承諾待ちのまま変わりません"));
    assert!(!output.stdout.contains(LEAVES) && !output.stdout.contains("先に sdh complete"));
    let found = delegations(&c);
    assert!(found.len() == 2 && found.iter().all(|d| d.revoked_at.is_empty()));
}

#[test]
fn ac_0028_30_revoke_active() {
    let c = with(&[marked(S2, B, 5)]);
    let before = c.records();
    let refused = delegate(&c, A, &["--story", S3, "-y"], "");
    assert!(refused.code == 1 && refused.stderr.contains("もう AI に任せています"));
    assert_eq!(c.records(), before);
    assert_eq!(delegate(&c, A, &["--revoke", "-y"], "").code, 0);
    assert!(!delegations(&c)[0].revoked_at.is_empty());
}

/// 委任を根拠に、日時 at に通った合議の記録。
fn passed_panel(c: &Confirming, name: &str, file: &str, at: &str) {
    let ground = delegations(c)[0].at.clone();
    let panel = merging::panel_text(name, "approved", 1, "");
    c.0.write(file, format!("{panel}delegation: \"{ground}\"\nat: \"{at}\"\n"));
}

#[test]
fn ac_0028_31_oldest_start() {
    let c = of(&two_changes(), &[of_change(marked(S1, A, 20))]);
    c.confirmed(&["field", "strategy", "model"]);
    let (first, second) = (ago(4), ago(2));
    passed_panel(&c, "change:CHG-0001", "spec/panels/change-CHG-0001.yaml", &first);
    passed_panel(&c, "change:CHG-0002", "spec/panels/change-CHG-0002.yaml", &second);
    review_feature(&c);
    assert_eq!(pass(&c, "feature").code, 0);
    assert_eq!(delegations(&c)[0].confirmed_at, first);

    let c = before_verify(&project(), &[marked(S1, A, 20)]);
    passed_panel(&c, "verify", VERIFY_PANEL, &first);
    assert_eq!(pass(&c, "verify").code, 0);
    assert_eq!(delegations(&c)[0].confirmed_at, first);
    // 通らない合議でも、記録を上書きする前に求めた日時を書く
    let c = before_verify(&project(), &[marked(S1, A, 20)]);
    passed_panel(&c, "verify", VERIFY_PANEL, &first);
    assert_eq!(c.panel("verify", &votes(1)).code, 1);
    assert_eq!(delegations(&c)[0].confirmed_at, first);
}

const ALSO_WAITS: &str = "ほかに、ストーリー STORY-0001 の作業も承諾を待っています";

#[test]
fn ac_0028_32_other_work_waits() {
    let given = [awaiting(S1, A), awaiting(S2, A)];
    let stale = acceptable(&given);
    change_feature(&stale);
    let valid = acceptable(&given);
    for output in [complete(&stale, A, "y\n"), complete(&valid, A, "n\n")] {
        assert!(output.code == 1 && output.stdout.contains(ALSO_WAITS) && output.stdout.contains("sdh delegate --revoke"));
    }
    assert_eq!(delegate(&valid, A, &["--revoke", "-y"], "").code, 0);
    assert_eq!(complete(&valid, A, "y\n").code, 0);
    let found = delegations(&valid);
    assert!(!found[0].completed_at.is_empty() && found[1].completed_at.is_empty() && !found[1].revoked_at.is_empty());
}

#[test]
fn ac_0028_33_left_behind_others() {
    let c = acceptable(&[marked(S1, A, 20), awaiting(S2, B)]);
    let before = delegations(&c);
    let shown = status(&c, A);
    let line = shown.lines().find(|line| line.starts_with(LEFT_BEHIND)).unwrap();
    assert!(line.contains("sdh delegate --story STORY-0001") && !shown.contains("sdh complete"));
    assert_eq!(delegate(&c, A, &["--story", S1, "-y"], "").code, 0);
    assert_eq!(delegations(&c)[1], before[1]);
}

#[test]
fn ac_0028_35_revoke_hint() {
    let c = acceptable(&[awaiting(S1, A), awaiting(S2, A), marked(S3, B, 1)]);
    let output = complete(&c, A, "n\n");
    assert!(output.code == 1 && output.stdout.contains(ALSO_WAITS) && !output.stdout.contains("sdh delegate --revoke"));
}

#[test]
fn ac_0028_36_behind_expired() {
    let c = acceptable(&[expired(S1, A), marked(S1, A, 5), marked(S2, B, 1)]);
    let shown = status(&c, A);
    assert!(shown.contains(HUMAN_NEXT) && shown.contains("sdh complete"));
    let line = shown.lines().find(|line| line.starts_with(LEFT_BEHIND)).unwrap();
    assert!(line.contains("AI の合議には使えません") && line.contains("sdh delegate --story STORY-0001") && !line.contains("承諾もできません"));
    // いちばん新しい委任が任されたままなので、やめるまで任せ直せない
    assert!(line.contains("先に sdh delegate --revoke") && line.contains(S2) && line.contains(B));
}

/// 期限が過ぎて任せ直した作業がいちばん新しければ、やめるのではなく、承諾するよう案内する。
#[test]
fn a_redelegated_work_is_completed_before_another() {
    let c = acceptable(&[marked(S1, A, 40), expired(S2, A), marked(S2, A, 5)]);
    let shown = status(&c, A);
    let line = shown.lines().find(|line| line.starts_with(LEFT_BEHIND)).unwrap();
    assert!(line.contains("先に sdh complete で、ストーリー STORY-0002 の作業を承諾してから") && !line.contains("--revoke"));
}

/// この作業で確認した変更要求が 1 つも無ければ、承諾できない。
#[test]
fn a_change_confirmed_before_the_work_is_not_completed() {
    let c = of(&with_untraceable_change(project(), "CHG-0001"), &[of_change(started(marked(S1, A, 10), 3))]);
    verified(&c);
    c.signed(own_kind("change:"), "change:CHG-0001", B, &ago(20));
    let before = c.records();
    let output = complete(&c, A, "y\n");
    assert!(output.code == 1 && output.stdout.contains("承諾する変更要求がありません") && output.stdout.contains("次にすること：この作業の変更要求を確認する"));
    assert_eq!(c.records(), before);
    let shown = status(&c, A);
    assert!(shown.contains("次にすること：ストーリー STORY-0001 の変更要求の確認") && !shown.contains(ALL_DONE));
}

/// 資料のページ。sdh explain は、git の設定が A の端末で動かす。
#[cfg(unix)]
mod pages {
    use super::super::feat_0019_explain::running::Server;
    use super::*;

    const NO_COMMAND: &str = "人が打つコマンドはありません";
    const NO_HUMAN: &str = "人がすることは無い";

    fn start(c: &Confirming) -> Server {
        c.0.git(&["config", "user.email", A]);
        Server::start(&c.0)
    }

    fn has(page: &str, want: &str) -> bool {
        println!("実際: 「{want}」がある={}", page.contains(want));
        page.contains(want)
    }

    #[test]
    fn ac_0028_25_page() {
        let given = awaiting(S1, A);
        let over = expired(S1, A);
        let changes = of(&two_changes(), &[of_change(awaiting(S1, A))]);
        verified(&changes);
        for id in ["change:CHG-0001", "change:CHG-0002"] {
            changes.signed(own_kind(id), id, B, &ago(3));
        }
        let start_day = delegations(&changes)[0].clone();
        let cases = [
            (acceptable(std::slice::from_ref(&given)), deadline(&given), false, &["/j/", "/spec/"][..]),
            (acceptable(std::slice::from_ref(&over)), deadline(&over), true, &["/j/", "/spec/"]),
            (changes, deadline(&start_day), false, &["/j/", "/spec/", "/b/change:CHG-0001"]),
        ];
        for (c, until, is_expired, targets) in cases {
            let server = start(&c);
            for target in targets {
                let page = server.page(target);
                assert!(has(&page, "sdh complete") && !has(&page, NO_COMMAND) && !has(&page, NO_HUMAN), "{target}");
                assert!(has(&page, &until[..10]) && has(&page, "が過ぎているので") == is_expired, "{target}");
            }
        }
        // 承諾できる作業と、まだ確認していない変更要求が並ぶ案件
        let c = of(&with_untraceable_change(project(), "CHG-0001"), &[awaiting(S1, A)]);
        verified(&c);
        let server = start(&c);
        let (sheet, index) = (server.page("/j/"), server.page("/spec/"));
        assert!(has(&index, "AI の合議で") && !has(&index, NO_HUMAN) && !has(&sheet, NO_COMMAND));
        // 工程ごとの本文は id が変わるので、囲みの文で数える
        let shown = sheet.matches("次にすること：承諾").count();
        println!("実際: /j/ の承諾の案内={shown} 回");
        assert_eq!(shown, 1);

        let stale = acceptable(&[awaiting(S1, A)]);
        change_feature(&stale);
        let others = acceptable(&[awaiting(S1, B)]);
        let unverified = with(&[marked(S1, A, 5)]);
        unverified.confirmed(&EARLIER);
        for (i, c) in [stale, others, unverified].iter().enumerate() {
            let server = start(c);
            let (sheet, index) = (server.page("/j/"), server.page("/spec/"));
            assert!(!has(&sheet, "sdh complete") && !has(&index, "sdh complete"), "{i}");
            if i == 1 {
                assert!([&sheet, &index].iter().all(|page| has(page, &format!("任せた人（{B}）の承諾を待っています"))));
            }
            if i == 2 {
                assert!(has(&sheet, NO_COMMAND) && has(&index, NO_HUMAN));
            }
        }
    }

    /// 原則 1 件の spec/principles.yaml。
    const CANDIDATE: &str = "format: sdh/principles@1\nprinciples:\n  - id: PRN-0001-KEEP\n    statement: 利用者のデータは、確認なしに削除しない\n    rationale: 削除したデータは復元できない\n    stories: [STORY-0001]\n    doubts: []\n";

    #[test]
    fn ac_0028_37_principle_page() {
        // AC-0028-37-PRINCIPLE-PAGE
        let candidate = acceptable(&[awaiting(S1, A)]);
        candidate.0.write("spec/principles.yaml", CANDIDATE);
        candidate.commit_as(A);
        let deleted = with(&[awaiting(S1, A)]);
        deleted.0.write("spec/principles.yaml", CANDIDATE);
        verified(&deleted);
        let output = deleted.run(A, &["examine", "principles"], "y\n");
        println!("実際: examine={} {}", output.code, output.stderr);
        assert_eq!(output.code, 0);
        deleted.0.write("spec/principles.yaml", "format: sdh/principles@1\nprinciples: []\n");
        deleted.commit_as(A);
        for c in [candidate, deleted] {
            let server = start(&c);
            for target in ["/j/", "/spec/"] {
                let page = server.page(target);
                assert!(has(&page, "sdh examine principles") && !has(&page, "sdh complete"), "{target}");
                assert!(!has(&page, NO_COMMAND) && !has(&page, NO_HUMAN), "{target}");
            }
        }
    }

    #[test]
    fn ac_0028_34_redelegated() {
        let c = acceptable(&[expired(S1, A), marked(S1, A, 5)]);
        let shown = status(&c, A);
        assert!(shown.contains(HUMAN_NEXT) && shown.contains("sdh complete"));
        assert!(shown.contains("に任されています（ストーリー STORY-0001") && !shown.contains("過ぎ"));
        let page = start(&c).page("/j/");
        assert!(has(&page, "sdh complete") && !has(&page, "過ぎ"));
    }
}

/// 使い方だけを求めれば、人の端末でなくても出し、何も記録しない。
#[test]
fn help_is_shown_without_a_terminal() {
    let (mut stdin, mut stdout, mut stderr) = (std::io::Cursor::new(b""), vec![], vec![]);
    let console = &mut Console { stdin: &mut stdin, stdout: &mut stdout, stderr: &mut stderr, check_human: &|| Err("人の端末ではない".into()) };
    let code = sdh::confirmation::presentation::complete::complete(&["--help".to_string()], console);
    let shown = String::from_utf8(stderr).unwrap();
    println!("実際: 終了コード={code}\n{shown}");
    assert!(code == 2 && shown.starts_with("Usage of complete:"));
}
