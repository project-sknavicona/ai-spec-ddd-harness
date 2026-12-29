//! FEAT-0017-GATE の受入テストのうち、合議の記録を sdh panel が書いたと認める部分。
//! 委任と合議の記録から確かめ直す confirmation の処理を、入口からフックにつないで確かめる。

use std::time::Duration;

use sdh::confirmation::domain::delegation::Delegation;

use super::support::confirming::{AUTHOR, Confirming, full_project};
use super::support::{Output, enter, merging};

const PANEL: &str = "spec/panels/field.yaml";
const RECORD: &str = "spec/examinations/field.yaml";
const DELEGATIONS: &str = "spec/delegations.yaml";
const DELEGATED: &str = "2026-12-21T10:00:00+09:00";
const VOTED: &str = "2026-12-21T11:00:00+09:00";

/// 日時 at の委任をコミットした案件。revoked_at が空でなければ、その日時にやめている。
fn delegated(at: &str, revoked_at: &str) -> Confirming {
    let c = Confirming::new(&full_project());
    let mut records = c.files().delegations().unwrap();
    records.add(Delegation::new("STORY-0001", false, AUTHOR, at));
    if !revoked_at.is_empty() {
        let latest = records.latest().unwrap().clone();
        records.revoke(&latest, revoked_at);
    }
    c.files().save_delegations(&records).unwrap();
    c.commit_as(AUTHOR);
    c
}

/// 日時 at の委任を根拠に、field の合議が 11:00 に賛成 5 で通ったときの、合議と審査の記録。
fn records(at: &str) -> [String; 2] {
    let c = delegated(at, "");
    assert_eq!(c.panel("field", &c.votes("field", 5)).code, 0);
    [PANEL, RECORD].map(|file| {
        c.date(file, VOTED);
        c.0.read(file)
    })
}

/// Bash の実行の前のフックを呼び、合議と審査の記録を書き、実行の後のフックを呼ぶ。
fn written_by_bash(c: &Confirming, [panel, record]: &[String; 2]) -> Output {
    files_by_bash(c, &[(PANEL, panel), (RECORD, record)])
}

/// Bash の実行の前のフックを呼び、ファイル（パスと内容）を書き、実行の後のフックを呼ぶ。
fn files_by_bash(c: &Confirming, files: &[(&str, &str)]) -> Output {
    let cwd = c.0.path().to_str().unwrap().replace('\\', "\\\\");
    let input = format!(r#"{{"session_id":"s","cwd":"{cwd}","tool_name":"Bash","tool_input":{{"command":"python3 -c 'print(1)'"}}}}"#);
    let before = enter(&["hook", "pre-tool-use"], &input);
    assert_eq!((before.code, before.stdout.as_str(), before.stderr.as_str()), (0, "", ""));
    // ファイルの更新時刻は数ミリ秒の単位なので、開始時刻より確かに後にする
    std::thread::sleep(Duration::from_millis(20));
    for (file, content) in files {
        c.0.write(file, content);
    }
    let after = enter(&["hook", "post-tool-use"], &input);
    println!("実際: post-tool-use={after:?}");
    assert_eq!((after.code, after.stderr.as_str()), (0, ""));
    after
}

/// 差し戻しの理由に、合議の記録と審査の記録が入っているか。
fn refused(output: &Output) -> [bool; 2] {
    [PANEL, RECORD].map(|file| output.stdout.contains(file))
}

#[test]
fn ac_0017_32_panel_valid() {
    let output = written_by_bash(&delegated(DELEGATED, ""), &records(DELEGATED));
    assert_eq!(output.stdout, "");
}

#[test]
fn ac_0017_33_panel_forged() {
    let changed = |file: usize, from: &str, to: &str| {
        let mut records = records(DELEGATED);
        assert_eq!(records[file].matches(from).count(), 1);
        records[file] = records[file].replace(from, to);
        refused(&written_by_bash(&delegated(DELEGATED, ""), &records))
    };
    assert_eq!(changed(1, "by: ai-panel", "by: h@x"), [false, true]);
    assert_eq!(changed(0, "result: approved", "result: rejected"), [false, true]);
}

#[test]
fn ac_0017_34_panel_no_delegation() {
    let other = delegated("2026-12-21T09:00:00+09:00", "");
    assert_eq!(refused(&written_by_bash(&other, &records(DELEGATED))), [true, true]);
    for revoked_at in ["2026-12-21T10:30:00+09:00", VOTED] {
        assert_eq!(refused(&written_by_bash(&delegated(DELEGATED, revoked_at), &records(DELEGATED))), [true, true]);
    }
}

#[test]
fn ac_0017_47_panel_same_time() {
    assert_eq!(written_by_bash(&delegated(VOTED, ""), &records(VOTED)).stdout, "");
    let revoked_later = delegated(DELEGATED, "2026-12-21T11:01:00+09:00");
    assert_eq!(written_by_bash(&revoked_later, &records(DELEGATED)).stdout, "");
}

/// 合議の記録の、concerns の 2 行目をインデントせずに書いた、YAML として読めない形。
fn broken(panel: &str) -> String {
    let broken = panel.replacen("      reason: 票の理由0\n", "      reason: 票の理由0\n      concerns:\n          - a を直す\nb も直す\n", 1);
    assert_ne!(broken, panel);
    broken
}

fn protected(file: &str) -> String {
    format!("{file} は sdh コマンドだけが書く記録です。AI は書き換えません")
}

#[test]
fn ac_0017_50_panel_unreadable() {
    let [panel, record] = records(DELEGATED);
    let output = written_by_bash(&delegated(DELEGATED, ""), &[broken(&panel), record]);
    for file in [PANEL, RECORD] {
        assert!(output.stdout.contains(&format!("{}（{PANEL} を読めません: line ", protected(file))), "{file}");
    }
}

#[test]
fn ac_0017_51_readable() {
    let [panel, record] = records(DELEGATED);
    let by_person = record.replace("by: ai-panel", "by: h@x");
    let with_panel = written_by_bash(&delegated(DELEGATED, ""), &[panel, by_person.clone()]);
    let alone = files_by_bash(&with_broken_delegations(), &[(RECORD, &by_person)]);
    for output in [with_panel, alone] {
        assert!(refused(&output) == [false, true] && !output.stdout.contains("読めません"));
    }
}

/// 委任の記録が YAML として読めない状態でコミットしてある案件。
fn with_broken_delegations() -> Confirming {
    let c = delegated(DELEGATED, "");
    c.0.write(DELEGATIONS, "delegations:\n    - story: 'a\nb\n");
    c.commit_as(AUTHOR);
    c
}

#[test]
fn ac_0017_52_signoff_unreadable() {
    let [panel, record] = records(DELEGATED);
    let output = written_by_bash(&delegated(DELEGATED, ""), &[panel.clone(), format!("{record}b\n")]);
    assert_eq!(refused(&output), [false, true]);
    assert!(output.stdout.contains(&format!("（{RECORD} を読めません: ")));

    let output = written_by_bash(&with_broken_delegations(), &[panel, record]);
    for file in [PANEL, RECORD] {
        assert!(output.stdout.contains(&format!("{}（{DELEGATIONS} を読めません: ", protected(file))), "{file}");
    }
}

const VERIFY_PANEL: &str = "spec/panels/verify.yaml";
const VERIFY_RECORD: &str = "spec/approvals/verify.yaml";

/// 委任をコミットした案件で、verify の合議が通ったときに、sdh panel が書く 3 つのファイル（合議・承認・委任）。書く前に戻しておく。
fn verify_by_panel(delegations: &[Delegation]) -> (Confirming, [String; 3]) {
    let c = Confirming::new(&full_project());
    merging::write_delegations(&c.0, delegations);
    c.commit_as(AUTHOR);
    c.confirmed(&["field", "strategy", "model", "feature"]).receipt(&[("0001-01", "pass")], false);
    c.commit_as(AUTHOR);
    assert_eq!(c.reviewed("verify", "").code, 0);
    assert_eq!(c.panel("verify", &c.votes("verify", 5)).code, 0);
    let written = [VERIFY_PANEL, VERIFY_RECORD, DELEGATIONS].map(|file| c.0.read(file));
    c.0.remove(VERIFY_PANEL);
    c.0.remove(VERIFY_RECORD);
    c.0.git(&["checkout", "-q", "HEAD", "--", DELEGATIONS]);
    (c, written)
}

/// 期限の始まっていない、印のある委任。
fn marked(story: &str, day: u32) -> Delegation {
    Delegation::new(story, false, AUTHOR, &format!("2026-12-{day:02}T10:00:00Z")).until_completed()
}

#[test]
fn ac_0017_73_deadline_start() {
    let (c, [panel, record, delegations]) = verify_by_panel(&[marked("STORY-0001", 1)]);
    assert!(delegations.contains("confirmed_at"));
    let output = files_by_bash(&c, &[(VERIFY_PANEL, &panel), (VERIFY_RECORD, &record), (DELEGATIONS, &delegations)]);
    assert_eq!(output.stdout, "");
}

#[test]
fn ac_0017_74_forged_delegation() {
    let (old, latest) = (marked("STORY-0002", 1), marked("STORY-0001", 2));
    let (c, [panel, record, right]) = verify_by_panel(&[old.clone(), latest.clone()]);
    c.0.write(VERIFY_PANEL, &panel).write(VERIFY_RECORD, &record);
    c.commit_as(AUTHOR);
    let start = record.lines().find_map(|line| line.strip_prefix("at: ")).unwrap().trim_matches('"').to_string();
    assert!(right.contains(&start));
    let forged = [
        [old.clone(), Delegation { confirmed_at: "2026-12-28T00:00:00Z".into(), ..latest.clone() }],
        [old.clone(), Delegation { confirmed_at: start.clone(), completed_at: start.clone(), ..latest.clone() }],
        [old.clone(), Delegation { until: String::new(), ..latest.clone() }],
        [Delegation { confirmed_at: start, ..old }, latest],
    ];
    for delegations in forged {
        merging::write_delegations(&c.0, &delegations);
        let text = c.0.read(DELEGATIONS);
        c.0.git(&["checkout", "-q", "HEAD", "--", DELEGATIONS]);
        let output = files_by_bash(&c, &[(DELEGATIONS, &text)]);
        assert!(output.stdout.contains("\"decision\":\"block\"") && output.stdout.contains(DELEGATIONS), "{text}");
    }
}

/// 委任の期限の始まりが消えていても、合議の記録から補った期限の後の、合議の記録は認めない。
#[test]
fn a_panel_after_the_filled_deadline_is_refused() {
    let (c, [verify, record, _]) = verify_by_panel(&[marked("STORY-0001", 1)]);
    let dated = |text: &str, at: &str| -> String {
        text.lines().map(|line| if line.starts_with("at: ") { format!("at: \"{at}\"\n") } else { format!("{line}\n") }).collect()
    };
    c.0.write(VERIFY_PANEL, dated(&verify, "2026-12-02T10:00:00Z")).write(VERIFY_RECORD, dated(&record, "2026-12-02T10:00:00Z"));
    c.commit_as(AUTHOR);
    let feature = "spec/panels/feature.yaml";
    let is_refused = |at: &str| {
        let text = dated(&verify, at).replace("bundle: verify", "bundle: feature");
        let output = files_by_bash(&c, &[(feature, &text)]);
        c.0.remove(feature);
        output.stdout.contains(feature)
    };
    assert_eq!([is_refused("2026-12-16T10:00:00Z"), is_refused("2026-12-16T10:00:01Z")], [false, true]);
}
