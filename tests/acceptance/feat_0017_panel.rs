//! FEAT-0017-GATE の受入テストのうち、合議の記録を sdh panel が書いたと認める部分。
//! 委任と合議の記録から確かめ直す confirmation の処理を、入口からフックにつないで確かめる。

use std::time::Duration;

use sdh::confirmation::domain::delegation::Delegation;

use super::support::confirming::{AUTHOR, Confirming, full_project};
use super::support::{Output, enter};

const PANEL: &str = "spec/panels/field.yaml";
const RECORD: &str = "spec/examinations/field.yaml";
const DELEGATED: &str = "2026-12-21T10:00:00+09:00";
const VOTED: &str = "2026-12-21T11:00:00+09:00";

/// 日時 at の委任をコミットした案件。revoked_at が空でなければ、その日時にやめている。
fn delegated(at: &str, revoked_at: &str) -> Confirming {
    let c = Confirming::new(&full_project());
    let mut records = c.files().delegations().unwrap();
    records.add(Delegation::new("STORY-0001", false, AUTHOR, at));
    if !revoked_at.is_empty() {
        records.revoke_latest(revoked_at);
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
    let cwd = c.0.path().to_str().unwrap().replace('\\', "\\\\");
    let input = format!(r#"{{"session_id":"s","cwd":"{cwd}","tool_name":"Bash","tool_input":{{"command":"python3 -c 'print(1)'"}}}}"#);
    let before = enter(&["hook", "pre-tool-use"], &input);
    assert_eq!((before.code, before.stdout.as_str(), before.stderr.as_str()), (0, "", ""));
    // ファイルの更新時刻は数ミリ秒の単位なので、開始時刻より確かに後にする
    std::thread::sleep(Duration::from_millis(20));
    c.0.write(PANEL, panel).write(RECORD, record);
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
