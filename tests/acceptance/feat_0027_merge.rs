//! FEAT-0027-MERGE の受入テスト：git のマージの途中で、確認の記録を合わせる。
//! 本物の git でマージを始め、実行ファイルを動かす。

use sdh::confirmation::application::project::ConfirmedProject;
use sdh::confirmation::domain::delegation::{CompletedBundle, Delegation};
use sdh::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use sdh::confirmation::domain::restart::{Restart, RestartRecords};
use sdh::confirmation::domain::risk::{AcceptedRisk, RiskRecords};
use sdh::confirmation::domain::signoff::{SignedBy, Signoff};
use sdh::confirmation::domain::waiver::{Waiver, WaiverRecords};
use sdh::confirmation::infrastructure::record_files::RecordFiles;
use sdh::specification::application::load::load;

use super::support::confirming::*;
use super::support::merging::*;
use super::support::{Output, Workspace, repo_file};

const MODEL_APPROVAL: &str = "spec/approvals/model.yaml";
const MODEL_PANEL: &str = "spec/panels/model.yaml";
const MODEL_REVIEW: &str = "spec/reviews/model.yaml";
const MODEL_RESOLUTIONS: &str = "spec/resolutions/model.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const UNREADABLE: &str = "delegations: [\n";

fn run(w: &Workspace) -> Output {
    let output = w.sdh(&["merge-records"]);
    println!("実際: sdh merge-records 終了コード={}\n{}{}", output.code, output.stdout, output.stderr);
    output
}

/// base を変えて分かれる前とし、両側を変えて、マージの途中にした案件。
fn merging(base: Change, ours: Change, theirs: Change) -> Workspace {
    let w = Workspace::empty();
    w.write("spec/harness.yaml", "format: sdh/harness@1\nname: t\n").init_git("dev@example.com");
    base(&w);
    diverged(&w, ours, theirs);
    start_merge(&w);
    w
}

/// 合わせて、成功した案件と出力。
fn merged(base: Change, ours: Change, theirs: Change) -> (Workspace, Output) {
    let w = merging(base, ours, theirs);
    let output = run(&w);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    (w, output)
}

fn put<'a>(path: &'a str, text: &'a str) -> impl Fn(&Workspace) + 'a {
    move |w| {
        w.write(path, text);
    }
}

/// ファイルの中身。無ければ None。
fn content(w: &Workspace, path: &str) -> Option<String> {
    let text = w.join(path).exists().then(|| w.read(path));
    println!("実際: {path}={text:?}");
    text
}

/// 委任の一覧を書く処理。
fn delegating(delegations: Vec<Delegation>) -> impl Fn(&Workspace) {
    move |w| write_delegations(w, &delegations)
}

fn revoked(delegation: Delegation, day: u32) -> Delegation {
    Delegation { revoked_at: on(day), ..delegation }
}

#[test]
fn ac_0027_01_not_merging() {
    let clean = Workspace::empty();
    clean.write("a", "").init_git("dev@example.com").commit_all("a");
    let two = merging(&nothing, &delegating(vec![delegation("STORY-0001", 1)]), &delegating(vec![delegation("STORY-0002", 2)]));
    add_second_head(&two);
    let before = two.read(DELEGATIONS);
    for w in [&clean, &Workspace::empty(), &two] {
        let output = run(w);
        assert!(output.code == 2 && output.stderr.contains("git merge --no-commit --no-ff"));
    }
    assert_eq!(two.read(DELEGATIONS), before);
}

#[test]
fn ac_0027_02_delegations() {
    let [a, b, c] = [("STORY-0001", 1), ("STORY-0002", 3), ("STORY-0003", 2)].map(|(story, day)| delegation(story, day));
    let (w, _) = merged(&delegating(vec![a.clone()]), &delegating(vec![a.clone(), b.clone()]), &delegating(vec![a.clone(), c.clone()]));
    assert_eq!(delegated(&w), [a, c, b]);
}

#[test]
fn ac_0027_03_revoked() {
    let [a, b, c] = [("STORY-0001", 1), ("STORY-0002", 11), ("STORY-0003", 12)].map(|(story, day)| delegation(story, day));
    for (ours, theirs, want) in [(Some(5), None, 5), (Some(7), Some(6), 6), (Some(6), Some(7), 6)] {
        let end = |day: Option<u32>| day.map_or(a.clone(), |day| revoked(a.clone(), day));
        let (w, _) = merged(&delegating(vec![a.clone()]), &delegating(vec![end(ours), b.clone()]), &delegating(vec![end(theirs), c.clone()]));
        assert_eq!(delegated(&w), [revoked(a.clone(), want), b.clone(), c.clone()]);
    }
}

fn waiver(message: &str, bundle: &str, reason: &str, day: u32) -> Waiver {
    let text = |s: &str| s.to_string();
    Waiver { law: text("L"), trace: text("t"), message: text(message), reason: text(reason), bundle: text(bundle), by: text("h@x"), at: on(day), until: String::new() }
}

fn waiving(waivers: Vec<Waiver>) -> impl Fn(&Workspace) {
    move |w| {
        let mut records = WaiverRecords::default();
        records.replace(waivers.clone());
        RecordFiles::new(w.path()).save_waivers(&records).unwrap();
    }
}

/// 作業フォルダーの受容の、警告の文と理由。
fn waived(w: &Workspace) -> Vec<(String, String)> {
    let found: Vec<_> = RecordFiles::new(w.path()).waivers().unwrap().waivers.into_iter().map(|w| (w.message, w.reason)).collect();
    println!("実際: 受容={found:?}");
    found
}

fn pairs(want: &[(&str, &str)]) -> Vec<(String, String)> {
    want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn ac_0027_04_waivers() {
    let ours = waiving(vec![waiver("同じ", "model", "自分", 5), waiver("い", "field", "自分だけ", 1), waiver("あ", "model", "自分だけ", 1)]);
    let theirs = waiving(vec![waiver("同じ", "model", "相手", 4), waiver("う", "field", "相手だけ", 9)]);
    let (w, _) = merged(&nothing, &ours, &theirs);
    assert_eq!(waived(&w), pairs(&[("い", "自分だけ"), ("う", "相手だけ"), ("あ", "自分だけ"), ("同じ", "自分")]));
}

#[test]
fn ac_0027_20_waiver_clash() {
    let base = waiving(vec![waiver("1", "model", "前", 1), waiver("2", "model", "前", 1)]);
    let ours = waiving(vec![waiver("2", "model", "自分", 5)]);
    let theirs = waiving(vec![waiver("1", "model", "相手", 1), waiver("2", "model", "相手", 5)]);
    let (w, _) = merged(&base, &ours, &theirs);
    assert_eq!(waived(&w), pairs(&[("1", "相手"), ("2", "相手")]));
}

fn restart(reason: &str, day: u32) -> Restart {
    Restart { from: "field".into(), reason: reason.into(), by: "h@x".into(), at: on(day) }
}

fn restarting(restarts: Vec<Restart>) -> impl Fn(&Workspace) {
    move |w| {
        let mut records = RestartRecords::default();
        restarts.iter().for_each(|r| records.add(r.clone()));
        RecordFiles::new(w.path()).save_restarts(&records).unwrap();
    }
}

fn restarted(w: &Workspace) -> Vec<String> {
    let found: Vec<_> = RecordFiles::new(w.path()).restarts().unwrap().restarts.into_iter().map(|r| r.reason).collect();
    println!("実際: 見直し={found:?}");
    found
}

fn resolution(note: &str, day: u32) -> Resolution {
    let text = |s: &str| s.to_string();
    Resolution { key: text("R1:x"), rule: text("R1"), title: text("t"), how: text("fixed"), note: text(note), by: text("h@x"), at: on(day), via: text("resolve") }
}

fn resolving(entries: Vec<Resolution>) -> impl Fn(&Workspace) {
    move |w| {
        let mut records = ResolutionRecords::empty(&bundle("model"));
        records.add(&bundle("model"), entries.clone());
        RecordFiles::new(w.path()).save_resolutions(&bundle("model"), &records).unwrap();
    }
}

fn resolved(w: &Workspace) -> Vec<String> {
    let found: Vec<_> = RecordFiles::new(w.path()).resolutions(&bundle("model")).unwrap().entries.into_iter().map(|r| r.note).collect();
    println!("実際: 対処={found:?}");
    found
}

#[test]
fn ac_0027_05_appended() {
    let base = |w: &Workspace| {
        restarting(vec![restart("前", 1)])(w);
        resolving(vec![resolution("前 1", 1), resolution("前 2", 1)])(w);
    };
    let ours = |w: &Workspace| {
        restarting(vec![restart("前", 1), restart("自分 3 日", 3), restart("自分 5 日", 5)])(w);
        resolving(vec![resolution("前 2", 1), resolution("自分 3 日", 3), resolution("自分 5 日", 5)])(w);
    };
    let theirs = |w: &Workspace| {
        restarting(vec![restart("前", 1), restart("相手 4 日", 4), restart("相手 5 日", 5)])(w);
        resolving(vec![resolution("前 1", 1), resolution("前 2", 1), resolution("相手 4 日", 4), resolution("相手 5 日", 5)])(w);
    };
    let (w, _) = merged(&base, &ours, &theirs);
    assert_eq!(restarted(&w), ["前", "自分 3 日", "相手 4 日", "相手 5 日", "自分 5 日"]);
    assert_eq!(resolved(&w), ["前 2", "自分 3 日", "相手 4 日", "相手 5 日", "自分 5 日"]);
}

#[test]
fn ac_0027_21_same_entry() {
    let ours = restarting(vec![restart("同じ", 1), restart("自分", 2)]);
    let theirs = restarting(vec![restart("同じ", 1), restart("相手", 3)]);
    let (w, _) = merged(&nothing, &ours, &theirs);
    assert_eq!(restarted(&w), ["同じ", "自分", "相手"]);
}

#[test]
fn ac_0027_22_empty() {
    let [first, second] = [resolution("1", 1), resolution("2", 2)];
    let base = resolving(vec![first.clone(), second.clone()]);
    let (w, output) = merged(&base, &resolving(vec![second]), &resolving(vec![first]));
    assert_eq!(content(&w, MODEL_RESOLUTIONS), None);
    assert!(output.stdout.contains(&format!("{MODEL_RESOLUTIONS}：両方を合わせた（削除）")));
}

/// 離れた 2 行を変えられる、承認の記録の代わり。
fn lines(first: &str, last: &str) -> String {
    format!("bundle: model\nfirst: {first}\n{}last: {last}\n", "# 同じ行\n".repeat(8))
}

#[test]
fn ac_0027_06_mixed() {
    let [base, ours, theirs] = [lines("前", "前"), lines("自分", "前"), lines("前", "相手")];
    let w = merging(&put(MODEL_APPROVAL, &base), &put(MODEL_APPROVAL, &ours), &put(MODEL_APPROVAL, &theirs));
    assert_eq!(content(&w, MODEL_APPROVAL), Some(lines("自分", "相手")));
    let output = run(&w);
    assert_eq!((output.code, content(&w, MODEL_APPROVAL)), (0, Some(theirs)));
    assert!(output.stdout.contains(&format!("{MODEL_APPROVAL}：相手の側\n")));
}

#[test]
fn ac_0027_07_group_cross() {
    let base = |w: &Workspace| {
        w.write(MODEL_REVIEW, "x: 前\n").write(MODEL_APPROVAL, "x: 前\n");
    };
    let (w, _) = merged(&base, &put(MODEL_REVIEW, "x: 自分\n"), &put(MODEL_APPROVAL, "x: 相手\n"));
    assert_eq!(content(&w, MODEL_REVIEW).as_deref(), Some("x: 前\n"));
    assert_eq!(content(&w, MODEL_APPROVAL).as_deref(), Some("x: 相手\n"));
}

#[test]
fn ac_0027_08_rejected() {
    const PANEL: &str = "spec/panels/verify.yaml";
    const APPROVAL: &str = "spec/approvals/verify.yaml";
    type Vote = Option<(&'static str, i64)>;
    let cases: [(Vote, Vote, bool); 7] = [
        (Some(("rejected", 2)), Some(("approved", 1)), true),
        (Some(("rejected", 2)), None, true),
        (Some(("rejected", 1)), Some(("rejected", 2)), false),
        (Some(("rejected", 1)), Some(("rejected", 1)), false),
        (Some(("approved", 1)), Some(("approved", 1)), false),
        (Some(("approved", 1)), None, false),
        (Some(("approved", 1)), Some(("rejected", 1)), false),
    ];
    for (ours, theirs, keeps_ours) in cases {
        println!("実際: 自分の側={ours:?} 相手の側={theirs:?}");
        let text = |vote: Vote, side: &str| vote.map(|(result, round)| panel_text("verify", result, round, side));
        let side = |vote: Vote, side: &'static str| {
            move |w: &Workspace| {
                w.write(APPROVAL, format!("x: {side}\n"));
                if let Some(text) = text(vote, side) {
                    w.write(PANEL, text);
                }
            }
        };
        let (w, _) = merged(&nothing, &side(ours, "自分"), &side(theirs, "相手"));
        assert_eq!(content(&w, PANEL), if keeps_ours { text(ours, "自分") } else { text(theirs, "相手") });
        assert_eq!(content(&w, APPROVAL).as_deref(), Some("x: 相手\n"));
    }
}

/// 審査・承認のコマンドを動かせる案件を、マージの途中にする。
fn confirming(ours: Change, theirs: Change) -> Confirming {
    let c = Confirming::new(&full_project());
    diverged(&c.0, ours, theirs);
    start_merge(&c.0);
    c
}

/// verify を day 日に人が承認した記録を書く処理。
fn verified(day: u32) -> impl Fn(&Workspace) {
    move |w| {
        w.write("spec/approvals/verify.yaml", format!("format: sdh/approval@1\nbundle: verify\nkind: approval\nby: h@x\nat: \"{}\"\n", on(day)));
    }
}

fn status(w: &Workspace) -> String {
    let output = w.sdh(&["status"]);
    println!("実際: sdh status\n{}", output.stdout);
    output.stdout
}

const ENTRUSTED: &str = "に任されています";

#[test]
fn ac_0027_09_delegation_used() {
    let ours = |w: &Workspace| {
        write_delegations(w, &[delegation("STORY-0001", 1)]);
        w.write("spec/panels/verify.yaml", panel_text("verify", "rejected", 1, ""));
    };
    let theirs = |w: &Workspace| {
        write_delegations(w, &[delegation("STORY-0002", 2)]);
        verified(3)(w);
    };
    let c = confirming(&ours, &theirs);
    assert_eq!(run(&c.0).code, 0);
    let status = status(&c.0);
    assert!(status.contains("使い終わり") && !status.contains(ENTRUSTED));
}

#[test]
fn ac_0027_10_unchanged() {
    let [late, early, added] = [("STORY-0001", 5), ("STORY-0002", 3), ("STORY-0003", 4)].map(|(story, day)| delegation(story, day));
    let theirs = vec![late.clone(), early.clone(), added];
    let (w, output) = merged(&delegating(vec![late, early]), &put("spec/examinations/strategy.yaml", "x:   自分\n"), &delegating(theirs.clone()));
    assert_eq!(delegated(&w), theirs);
    assert_eq!(w.read(DELEGATIONS), w.git(&["show", "other:spec/delegations.yaml"]) + "\n");
    assert_eq!(content(&w, "spec/examinations/strategy.yaml").as_deref(), Some("x:   自分\n"));
    assert!(output.stdout.starts_with("書き換えた記録はありません\nいちばん新しい委任：STORY-0003"));
}

#[test]
fn ac_0027_23_same_sides() {
    let change = |note: &'static str| {
        move |w: &Workspace| {
            write_delegations(w, &[delegation("STORY-0001", 5), delegation("STORY-0002", 3)]);
            w.write("spec/panels/strategy.yaml", "votes: [\n").write("note", note);
        }
    };
    let w = merging(&delegating(vec![delegation("STORY-0001", 5)]), &change("自分"), &change("自分"));
    let before = (w.read(DELEGATIONS), w.read("spec/panels/strategy.yaml"));
    let output = run(&w);
    assert!(output.code == 0 && output.stdout.contains("書き換えた記録はありません"));
    assert_eq!((w.read(DELEGATIONS), w.read("spec/panels/strategy.yaml")), before);
}

#[test]
fn ac_0027_11_deleted() {
    let w = merging(&put(MODEL_APPROVAL, "x: 前\n"), &nothing, &|w| w.remove(MODEL_APPROVAL));
    w.write(MODEL_APPROVAL, "x: 前\n");
    let output = run(&w);
    assert_eq!((output.code, content(&w, MODEL_APPROVAL)), (0, None));
    assert!(output.stdout.contains(&format!("{MODEL_APPROVAL}：相手の側（削除）")));
}

#[test]
fn ac_0027_28_untouched() {
    let w = merging(&put(FIELD_RECORD, "x: 前\n"), &put("a", ""), &put("b", ""));
    w.write(FIELD_RECORD, "x: 途中\n").write(MODEL_APPROVAL, "x: 途中\n");
    let output = run(&w);
    assert!(output.code == 0 && output.stdout.contains(&format!("{FIELD_RECORD}：自分の側\n")));
    assert_eq!(content(&w, FIELD_RECORD).as_deref(), Some("x: 前\n"));
    assert_eq!(content(&w, MODEL_APPROVAL).as_deref(), Some("x: 途中\n"));
}

/// 両側が委任と model の承認を変え、相手の側の委任が読めない案件。
fn unreadable_theirs() -> Workspace {
    let ours = |w: &Workspace| {
        write_delegations(w, &[delegation("STORY-0001", 1), delegation("STORY-0002", 2)]);
        w.write(MODEL_APPROVAL, "x: 自分\n");
    };
    let theirs = |w: &Workspace| {
        w.write(DELEGATIONS, UNREADABLE).write(MODEL_APPROVAL, "x: 相手\n");
    };
    merging(&delegating(vec![delegation("STORY-0001", 1)]), &ours, &theirs)
}

#[test]
fn ac_0027_12_unreadable() {
    let w = unreadable_theirs();
    let before = w.read(DELEGATIONS);
    assert!(before.contains("<<<<<<<"));
    let output = run(&w);
    assert_eq!((output.code, w.read(DELEGATIONS)), (1, before));
    let reason = output.stderr.split("spec/delegations.yaml の相手の側を読めません: ").nth(1).unwrap().lines().next().unwrap();
    assert!(!reason.trim().is_empty() && output.stderr.contains("人に端末で直してもらって"));
    assert_eq!(content(&w, MODEL_APPROVAL).as_deref(), Some("x: 相手\n"));
    assert!(output.stdout.contains("分からない") && !output.stdout.contains("委任が無い") && !output.stdout.contains("git add"));
}

#[test]
fn ac_0027_24_unreadable_kinds() {
    let [a, b] = [delegation("STORY-0001", 1), delegation("STORY-0002", 2)];
    let base = merging(&put(DELEGATIONS, UNREADABLE), &delegating(vec![a.clone()]), &delegating(vec![b.clone()]));
    let undated = Delegation { at: "きのう".into(), ..a.clone() };
    let ours = merging(&nothing, &delegating(vec![undated]), &delegating(vec![b]));
    for (w, side) in [(base, "分かれる前"), (ours, "自分の側")] {
        let output = run(&w);
        assert!(output.code == 1 && output.stderr.contains(&format!("spec/delegations.yaml の{side}を読めません")));
    }
    let group = |panel: &'static str, side: &'static str| {
        move |w: &Workspace| {
            w.write(MODEL_PANEL, panel).write(MODEL_APPROVAL, format!("x: {side}\n")).write(MODEL_REVIEW, format!("x: {side}\n"));
        }
    };
    let w = merging(&nothing, &group("votes: [\n", "自分"), &group("result: approved\n", "相手"));
    let before = [MODEL_PANEL, MODEL_APPROVAL, MODEL_REVIEW].map(|path| w.read(path));
    let output = run(&w);
    assert!(output.code == 1 && output.stderr.contains(&format!("{MODEL_PANEL} の自分の側を読めません")));
    assert_eq!(output.stderr.matches("を読めません").count(), 1);
    assert_eq!([MODEL_PANEL, MODEL_APPROVAL, MODEL_REVIEW].map(|path| w.read(path)), before);
}

#[test]
fn ac_0027_25_not_read() {
    let (w, output) = merged(&delegating(vec![delegation("STORY-0001", 1)]), &nothing, &put(DELEGATIONS, UNREADABLE));
    assert_eq!(content(&w, DELEGATIONS).as_deref(), Some(UNREADABLE));
    assert!(output.stdout.contains("分からない") && !output.stdout.contains("委任が無い"));
    let (w, _) = merged(&nothing, &put(MODEL_APPROVAL, "x: 自分\n"), &put(MODEL_APPROVAL, "x: [\n"));
    assert_eq!(content(&w, MODEL_APPROVAL).as_deref(), Some("x: [\n"));
}

#[test]
fn ac_0027_26_fixed_by_hand() {
    let w = unreadable_theirs();
    run(&w);
    write_delegations(&w, &[delegation("STORY-0001", 1), delegation("STORY-0002", 2), delegation("STORY-0003", 3)]);
    let fixed = w.read(DELEGATIONS);
    let output = run(&w);
    assert_eq!((output.code, w.read(DELEGATIONS)), (1, fixed));
    assert!(output.stderr.contains("sdh merge-records をやり直さずに、git add してコミットしてください"));
    assert!(output.stdout.contains(&format!("いちばん新しい委任：STORY-0003（{}）", on(3))));
}

#[test]
fn ac_0027_13_output() {
    let w = merging(&nothing, &delegating(vec![delegation("STORY-0001", 1)]), &delegating(vec![delegation("STORY-0002", 2)]));
    let unmerged = w.git(&["ls-files", "-u"]);
    assert!(!unmerged.is_empty());
    let first = run(&w);
    let after = w.read(DELEGATIONS);
    let positions = [
        "spec/delegations.yaml：両方を合わせた\n".to_string(),
        format!("いちばん新しい委任：STORY-0002（{}）", on(2)),
        "git add".into(),
        "コミットを終えたら、確認し直す工程を sdh status".into(),
        "sdh delegate --story".into(),
    ]
    .map(|text| first.stdout.find(&text).unwrap_or_else(|| panic!("{text} が無い")));
    assert!(first.code == 0 && positions.is_sorted());
    let second = run(&w);
    assert!(second.code == 0 && second.stdout.starts_with("書き換えた記録はありません\n"));
    assert_eq!((w.read(DELEGATIONS), w.git(&["ls-files", "-u"])), (after, unmerged));
}

/// 文書のうち、マージの進め方の章。次の同じ深さの見出しの前まで。
fn merge_chapter(path: &str) -> String {
    let text = repo_file(path);
    let start = text.find("\n## ほかのブランチをマージする").unwrap_or_else(|| panic!("{path} に章がありません")) + 1;
    let end = text[start + 3..].find("\n## ").map_or(text.len(), |at| start + 3 + at);
    println!("実際: {path}\n{}", &text[start..end]);
    text[start..end].to_string()
}

#[test]
fn ac_0027_14_guide() {
    for path in ["skills/sdh-run/SKILL.md", "docs/04-tool.md"] {
        let chapter = merge_chapter(path);
        let mut rest = chapter.as_str();
        for step in ["git merge --no-commit --no-ff", "sdh merge-records", "git add", "sdh status", "sdh delegate"] {
            let at = rest.find(step).unwrap_or_else(|| panic!("{path} に、順に {step} がありません"));
            rest = &rest[at + step.len()..];
        }
        let commit = chapter.find("マージをコミットします").unwrap();
        assert!(chapter[commit..].contains("sdh env attest"), "{path} に、コミットの後の sdh env attest がありません");
        for text in ["先に `spec/field.yaml`", "git checkout HEAD -- ", "人に端末で直してもらいます"] {
            assert!(chapter.contains(text), "{path} に {text} がありません");
        }
    }
}

#[test]
fn ac_0027_15_no_ancestor() {
    let w = Workspace::empty();
    w.init_git("dev@example.com");
    write_delegations(&w, &[delegation("STORY-0001", 2)]);
    w.commit_all("自分の側");
    w.git(&["checkout", "-q", "--orphan", "other"]);
    write_delegations(&w, &[delegation("STORY-0002", 1)]);
    w.commit_all("相手の側");
    w.git(&["checkout", "-q", "main"]);
    start_merge(&w);
    assert_eq!(run(&w).code, 0);
    assert_eq!(delegated(&w), [delegation("STORY-0002", 1), delegation("STORY-0001", 2)]);
}

#[test]
fn ac_0027_16_modify_delete() {
    let w = merging(&put(MODEL_APPROVAL, "x: 前\n"), &put(MODEL_APPROVAL, "x: 自分\n"), &|w| w.remove(MODEL_APPROVAL));
    assert_eq!(content(&w, MODEL_APPROVAL).as_deref(), Some("x: 自分\n"));
    assert_eq!((run(&w).code, content(&w, MODEL_APPROVAL)), (0, None));
}

#[test]
fn ac_0027_17_still_stale() {
    let c = Confirming::new(&full_project());
    let by_panel = |w: &Workspace, id: &str, day: u32| {
        w.write(&format!("spec/features/{id}.yaml"), format!("format: sdh/feature@1\nid: {id}\ntitle: {id}\n"));
        write_delegations(w, &[delegation("STORY-0001", day)]);
        let panel = panel_text("feature", "approved", 1, "");
        w.write("spec/panels/feature.yaml", format!("{panel}delegation: \"{at}\"\nat: \"{at}\"\n", at = on(day)));
        let loaded = load(w.path()).unwrap_or_else(|_| panic!("spec/ がありません"));
        let project = ConfirmedProject::new(&loaded);
        for name in ["field", "strategy", "model", "feature"] {
            let signed = SignedBy { by: "ai-panel".into(), at: on(day), tool_version: VERSION.into() };
            let name = bundle(name);
            let record = Signoff::new(own_kind(&name.to_string()), &name, &signed, project.snapshot(&name).unwrap(), project.next_round(name.stage()));
            project.records.save_signoff(&name, &record).unwrap();
        }
        assert!(project.is_valid(&bundle("feature")));
    };
    diverged(&c.0, &|w| by_panel(w, "FEAT-0002", 2), &|w| by_panel(w, "FEAT-0003", 3));
    start_merge(&c.0);
    assert_eq!(run(&c.0).code, 0);
    c.commit_as(AUTHOR);
    assert!(c.is_valid("model") && !c.is_valid("feature"));
    let status = status(&c.0);
    let feature = status.lines().find(|line| line.starts_with("feature")).unwrap();
    assert!(feature.contains("失効") && status.contains("次にすること：feature"));
}

#[test]
fn ac_0027_18_delegation_order() {
    let theirs = |w: &Workspace| {
        write_delegations(w, &[delegation("STORY-0002", 2)]);
        verified(3)(w);
    };
    let c = confirming(&delegating(vec![delegation("STORY-0001", 1)]), &theirs);
    let output = run(&c.0);
    assert!(output.stdout.contains(&format!("いちばん新しい委任：STORY-0002（{}）：使い終わった", on(2))));
    c.commit_as(AUTHOR);
    assert!(status(&c.0).contains("使い終わり"));
}

#[test]
fn ac_0027_19_reopened() {
    let theirs = |w: &Workspace| {
        write_delegations(w, &[delegation("STORY-0002", 1)]);
        verified(2)(w);
    };
    let c = confirming(&delegating(vec![delegation("STORY-0001", 3)]), &theirs);
    let output = run(&c.0);
    assert!(output.stdout.contains(&format!("いちばん新しい委任：STORY-0001（{}）：任されている", on(3))));
    // 自分の作業の委任かもしれないので、やめるよう断定しない
    assert!(output.stdout.contains("任されたままなら、") && !output.stdout.contains("任されたままなので"));
    c.commit_as(AUTHOR);
    let status = status(&c.0);
    assert!(status.contains(ENTRUSTED) && status.contains("STORY-0001"));
}

#[test]
fn ac_0027_27_delegation_state() {
    let mine = delegation("STORY-0001", 1);
    let active = confirming(&delegating(vec![mine.clone()]), &delegating(vec![delegation("STORY-0002", 2)]));
    let ended = confirming(&delegating(vec![mine]), &delegating(vec![revoked(delegation("STORY-0002", 2), 3)]));
    let none = confirming(&put("a", ""), &put("b", ""));
    for (c, state, is_active) in [(active, "STORY-0002（2026-01-02T00:00:00Z）：任されている", true), (ended, "：やめた", false), (none, "委任が無い", false)] {
        let output = run(&c.0);
        assert!(output.code == 0 && output.stdout.contains(state));
        assert!(output.stdout.contains("自分の作業のものでなければ、人に sdh delegate --story"));
        assert_eq!(output.stdout.contains("先に sdh delegate --revoke"), is_active);
    }
}

#[test]
fn extra_arguments_are_refused() {
    let output = Workspace::empty().sdh(&["merge-records", "model"]);
    assert!(output.code == 2 && output.stderr.contains("使い方: sdh merge-records"));
}

/// 1 月 5 日に任せた、印のある委任。
fn marked() -> Delegation {
    delegation("STORY-0001", 5).until_completed()
}

fn accepted(delegation: Delegation, day: u32, bundle: &str) -> Delegation {
    Delegation { completed_at: on(day), completed: vec![CompletedBundle { bundle: bundle.into(), at: on(day) }], ..delegation }
}

#[test]
fn ac_0027_33_completion() {
    let started = |day: u32| Delegation { confirmed_at: on(day), ..marked() };
    let cases = [
        (started(8), started(7), started(7)),
        (accepted(started(6), 8, "verify"), revoked(started(6), 9), revoked(accepted(started(6), 8, "verify"), 9)),
        (accepted(started(6), 9, "change:CHG-0001"), accepted(started(6), 8, "verify"), accepted(started(6), 8, "verify")),
        (started(7), accepted(marked(), 8, "verify"), accepted(started(7), 8, "verify")),
    ];
    for (i, (ours, theirs, want)) in cases.into_iter().enumerate() {
        let (w, output) = merged(
            &delegating(vec![marked()]),
            &delegating(vec![delegation("STORY-0002", 1), ours]),
            &delegating(vec![delegation("STORY-0003", 2), theirs]),
        );
        assert_eq!(delegated(&w), [delegation("STORY-0002", 1), delegation("STORY-0003", 2), want], "{i}");
        if i == 1 {
            assert!(output.stdout.contains(&format!("いちばん新しい委任：STORY-0001（{}）：承諾した", on(5))));
        }
    }
}

#[test]
fn ac_0027_34_awaiting() {
    let days_ago = |days: i64| (chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let started = |days: i64| Delegation { confirmed_at: days_ago(days), ..marked() };
    let latest = [(started(3), "承諾待ち", true), (started(15), "期限が過ぎた", true), (accepted(started(15), 8, "verify"), "承諾した", false)];
    for (theirs, state, is_waiting) in latest {
        let c = confirming(&delegating(vec![delegation("STORY-0002", 1)]), &delegating(vec![theirs]));
        let output = run(&c.0);
        assert!(output.code == 0 && output.stdout.contains(&format!("いちばん新しい委任：STORY-0001（{}）：{state}", on(5))));
        if is_waiting {
            assert!(!output.stdout.contains("先に sdh delegate --revoke"));
        }
    }
}

fn risk(content: &str, level: &str, reason: &str, day: u32) -> AcceptedRisk {
    let text = String::from;
    AcceptedRisk { content: text(content), level: text(level), position: text("p"), reason: text(reason), by: text("h@x"), at: on(day), until: String::new() }
}

fn accepting(risks: Vec<AcceptedRisk>) -> impl Fn(&Workspace) {
    move |w| {
        let mut records = RiskRecords::default();
        records.replace(risks.clone());
        RecordFiles::new(w.path()).save_risks(&records).unwrap();
    }
}

#[test]
fn ac_0027_35_risks() {
    let base = accepting(vec![risk("A", "Low", "前", 1), risk("B", "Low", "前", 1)]);
    let ours = accepting(vec![risk("A", "High", "自分", 5), risk("C", "Low", "自分だけ", 2)]);
    let theirs = accepting(vec![risk("A", "Low", "相手", 4), risk("B", "Low", "相手", 3), risk("D", "Low", "相手だけ", 2)]);
    let (w, _) = merged(&base, &ours, &theirs);
    let found = RecordFiles::new(w.path()).risks().unwrap().risks;
    println!("実際: 容認={found:?}");
    let found: Vec<_> = found.iter().map(|r| (r.content.as_str(), r.level.as_str(), r.reason.as_str())).collect();
    assert_eq!(found, [("A", "High", "自分"), ("B", "Low", "相手"), ("C", "Low", "自分だけ"), ("D", "Low", "相手だけ")]);
}
