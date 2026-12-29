//! 審査・承認の取り消し。

use sdh::confirmation::domain::delegation::{Delegation, DelegationRecords};
use sdh::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use sdh::verdict::domain::confirmed::SignoffKind;
use sdh::verdict::domain::decision_point::resolution_key::ResolutionKey;

use crate::support::confirming::*;

const FIELD: &str = "spec/field.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const STRATEGY_RECORD: &str = "spec/examinations/strategy.yaml";

fn examined(c: &Confirming, name: &str, at: &str) -> String {
    c.signed(SignoffKind::Examination, name, AUTHOR, at);
    c.0.read(&format!("spec/examinations/{name}.yaml"))
}

/// field を審査した記録がある案件。まだコミットしていない。
fn with_record() -> Confirming {
    let c = Confirming::new(&full_project());
    examined(&c, "field", "2026-01-01T00:00:00Z");
    c
}

#[test]
fn ac_0012_59_undo() {
    let c = Confirming::new(&full_project());
    let first = examined(&c, "field", "2026-01-01T00:00:00Z");
    c.commit(FIELD, &(c.0.read(FIELD) + "# 変更\n"));
    examined(&c, "field", "2026-01-02T00:00:00Z");
    examined(&c, "strategy", "2026-01-02T00:00:00Z");
    c.commit_as(AUTHOR);
    assert_eq!(c.run(AUTHOR, &["undo", "-y"], "").code, 0);
    assert_eq!(c.0.read(FIELD_RECORD), first);
    assert!(!c.exists(STRATEGY_RECORD));
    assert_eq!(c.run(AUTHOR, &["undo", "-y"], "").code, 0);
    assert!(!c.exists(FIELD_RECORD));
}

fn accepted(key: &str, at: &str, via: &str) -> Resolution {
    Resolution::accepted(&ResolutionKey::written(key).unwrap(), "題", "理由", AUTHOR, at, via)
}

fn save_resolutions(c: &Confirming, name: &str, entries: Vec<Resolution>) {
    let mut records = ResolutionRecords::empty(&bundle(name));
    records.add(&bundle(name), entries);
    c.files().save_resolutions(&bundle(name), &records).unwrap();
}

#[test]
fn ac_0012_60_undo() {
    let c = with_record();
    let at = "2026-01-01T00:00:00Z";
    let fixed = Resolution::fixed(&ResolutionKey::written("F1:fixed").unwrap(), "題", "直した", AUTHOR, at);
    let all = [
        accepted("F1:examine", at, "examine"),
        accepted("F1:approve", at, "approve"),
        accepted("F1:panel", at, "panel"),
        accepted("F1:earlier", "2025-12-31T00:00:00Z", "examine"),
        fixed,
    ];
    save_resolutions(&c, "field", all.to_vec());
    save_resolutions(&c, "strategy", vec![accepted("S1:examine", at, "examine")]);
    assert_eq!(c.run(AUTHOR, &["undo", "-y"], "").code, 0);
    let left = c.files().resolutions(&bundle("field")).unwrap().entries;
    println!("実際: 残った対処={left:#?}");
    assert_eq!(left, all[2..]);
    assert!(!c.exists("spec/resolutions/strategy.yaml"));
}

#[test]
fn ac_0012_61_undo() {
    let c = with_record();
    let before = c.records();
    let output = c.run(APPROVER, &["undo", "-y"], "");
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("の記録ではないので取り消せません。取り消せるのは、記録した本人だけです"));
    assert_eq!(c.records(), before);
    assert_eq!(c.run("DEV@Example.com", &["undo", "-y"], "").code, 0);
    assert!(!c.exists(FIELD_RECORD));
}

#[test]
fn ac_0012_62_undo() {
    let c = Confirming::new(&full_project());
    c.signed(SignoffKind::Examination, "field", "ai-panel", "2026-01-05T00:00:00Z");
    let mut delegations = DelegationRecords::default();
    for (by, at) in [("old@example.com", "2026-01-01T00:00:00Z"), ("owner@example.com", "2026-01-04T00:00:00Z"), ("later@example.com", "2026-01-06T00:00:00Z")] {
        delegations.add(Delegation::new("STORY-0001", false, by, at));
    }
    c.files().save_delegations(&delegations).unwrap();
    for other in ["old@example.com", "later@example.com", "ai-panel"] {
        assert_eq!(c.run(other, &["undo", "-y"], "").code, 1);
        assert!(c.exists(FIELD_RECORD));
    }
    assert_eq!(c.run("owner@example.com", &["undo", "-y"], "").code, 0);
    assert!(!c.exists(FIELD_RECORD));
    // 委任と記録が同じ日時でも、その委任をした人が取り消せる
    c.signed(SignoffKind::Examination, "field", "ai-panel", "2026-01-06T00:00:00Z");
    assert_eq!(c.run("later@example.com", &["undo", "-y"], "").code, 0);
    assert!(!c.exists(FIELD_RECORD));
}

#[test]
fn ac_0012_63_undo() {
    let nothing = Confirming::new(&full_project()).run(AUTHOR, &["undo"], "y\n");
    assert_eq!((nothing.code, nothing.stderr.trim_end()), (1, "取り消す審査・承認の記録がありません"));

    let c = Confirming(full_project().on_disk());
    examined(&c, "field", "2026-01-01T00:00:00Z");
    let no_git = c.call(&["undo"], "y\n", &|| Ok(()));
    assert_eq!((no_git.code, no_git.stderr.trim_end()), (2, "git のリポジトリではないので、前の記録を取り出せません"));

    // 履歴を、いちばん新しいコミットまでにする
    let c = with_record();
    c.commit_as(AUTHOR);
    c.0.write(".git/shallow", c.0.git(&["rev-parse", "HEAD"]) + "\n");
    let shallow = c.run(AUTHOR, &["undo"], "y\n");
    assert!(shallow.code == 2 && shallow.stderr.contains("git fetch --unshallow"));
    assert!(c.exists(FIELD_RECORD));
}

#[test]
fn ac_0012_64_undo() {
    let c = with_record();
    let before = c.records();
    let output = c.run(AUTHOR, &["undo"], "n\n");
    assert!(output.code == 1 && output.stdout.ends_with("やめました\n"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0012_76_undo() {
    let c = Confirming::new(&full_project());
    let mut versions = vec![];
    for day in 1..=3 {
        c.commit(FIELD, &(c.0.read(FIELD) + "# 変更\n"));
        versions.push(examined(&c, "field", &format!("2026-01-0{day}T00:00:00Z")));
        c.commit_as(AUTHOR);
    }
    // 履歴の記録と、改行だけが違う形にする
    c.0.write(FIELD_RECORD, versions[2].replace('\n', "\r\n"));
    for want in [&versions[1], &versions[0]] {
        assert_eq!(c.run(AUTHOR, &["undo", "-y"], "").code, 0);
        assert_eq!(&c.0.read(FIELD_RECORD), want);
        c.commit_as(AUTHOR);
    }
    assert_eq!(c.run(AUTHOR, &["undo", "-y"], "").code, 0);
    assert!(!c.exists(FIELD_RECORD));
}

#[test]
fn ac_0012_77_undo() {
    let c = with_record();
    let before = c.records();
    assert_eq!(c.run(AUTHOR, &["undo", "field"], "y\n").code, 2);
    assert_eq!(c.run("", &["undo"], "y\n").code, 2);
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0012_81_undo() {
    let c = Confirming::new(&full_project());
    let by = "a@example.com";
    c.signed(SignoffKind::Examination, "field", by, "2026-01-01T00:00:00Z");
    c.commit_as(AUTHOR);
    let at = "2026-01-02T03:04:05Z";
    let field = c.signed(SignoffKind::Examination, "field", by, at);
    c.save(&field.folded_into(&bundle("model")));
    c.signed(SignoffKind::Approval, "model", by, at);
    save_resolutions(&c, "model", vec![accepted("M1:x", at, "approve")]);
    let output = c.run(by, &["undo", "-y"], "");
    let want = "いちばん新しい確認（2026-01-02T03:04:05Z・a@example.com）を取り消します
  - spec/examinations/field.yaml：field の審査（model の確認にまとめたもの）を取り消し、前の記録（2026-01-01・a@example.com）に復元する
  - spec/approvals/model.yaml：model の承認を取り消す（前の記録が無いので、記録を削除する）
  - spec/resolutions/model.yaml：この確認で残した「そのまま認めた」1 件を削除する（次の確認で、また理由を聞く）

取り消します（-y）
取り消しました：spec/examinations/field.yaml・spec/approvals/model.yaml・spec/resolutions/model.yaml（この変更をコミットしてください。続けて sdh undo を打てば、その前の確認も取り消せます）
";
    assert_eq!((output.code, output.stdout.as_str()), (0, want));
}

#[test]
fn ac_0012_82_undo() {
    let output = with_record().run(AUTHOR, &["undo"], "y\n");
    let (asked, _) = output.stdout.split_once("取り消しますか？ [y/N] ").expect("質問が無い");
    assert!(asked.ends_with("（前の記録が無いので、記録を削除する）\n\n"));
    // 答えを待つので、質問の後に改行しない
    assert!(output.stdout.contains("取り消しますか？ [y/N] 取り消しました："));
}

#[test]
fn ac_0012_88_undo_ground() {
    let [a, b, c] = ["a@example.com", "b@example.com", "c@example.com"];
    let on = |hour: u32| format!("2026-01-05T{hour:02}:00:00Z");
    // 場合：合議の記録の日時・結果・指す委任の日時、先に並ぶ人 C の委任の有無、取り消せる人
    let cases = [
        (12, "approved", 10, false, a),
        (13, "approved", 10, false, b),
        (12, "rejected", 10, false, b),
        (12, "approved", 9, false, b),
        (12, "approved", 10, true, a),
    ];
    for (at, result, ground, has_other_story, owner) in cases {
        println!("実際: 合議の日時={at} 結果={result} 根拠の委任={ground} 別のストーリーの委任={has_other_story} 取り消せる人={owner}");
        for who in [a, b] {
            let project = Confirming::new(&full_project());
            project.signed(SignoffKind::Examination, "field", "ai-panel", &on(12));
            let mut delegations = DelegationRecords::default();
            if has_other_story {
                delegations.add(Delegation::new("STORY-0002", false, c, &on(10)));
            }
            delegations.add(Delegation::new("STORY-0001", false, a, &on(10)));
            delegations.add(Delegation::new("STORY-0001", false, b, &on(11)));
            project.files().save_delegations(&delegations).unwrap();
            let panel = format!(
                "format: sdh/panel@1\nbundle: field\nstory: STORY-0001\ndelegation: \"{}\"\nround: 1\nresult: {result}\nat: \"{}\"\n",
                on(ground),
                on(at)
            );
            project.0.write("spec/panels/field.yaml", panel);
            let is_owner = who == owner;
            assert_eq!(project.run(who, &["undo", "-y"], "").code, if is_owner { 0 } else { 1 });
            assert_eq!(project.exists(FIELD_RECORD), !is_owner);
        }
    }
}
