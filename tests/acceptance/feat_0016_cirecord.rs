//! FEAT-0016-CIRECORD の受入テスト：CI での確認の記録の検査。
//! sdh ci signoffs は、GitHub Actions の環境変数を渡して、実行ファイルを動かす。記録は、テストの中で作る。

mod delegations;
mod panel_records;
mod range;
mod records;

use sdh::verdict::domain::confirmed::SignoffKind;

use super::support::confirming::*;
use super::support::{Output, Workspace, run_sdh};

const FIELD: &str = "spec/field.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const STRATEGY_RECORD: &str = "spec/examinations/strategy.yaml";
const NO_PROBLEM: &str = "審査・承認の記録に問題はありません\n";

/// GitHub Actions の外で実行する。args は `sdh ci signoffs` の後の引数。
fn ci(w: &Workspace, args: &[&str]) -> Output {
    run_ci(w, args, &[("GITHUB_ACTIONS", ""), ("GITHUB_EVENT_PATH", "")])
}

/// GitHub Actions の中で実行する。event は、イベントのファイルの中身。None なら、ファイルを渡さない。
fn ci_in_actions(w: &Workspace, args: &[&str], event: Option<&str>) -> Output {
    let path = w.join(".git/event.json");
    if let Some(event) = event {
        w.write(".git/event.json", event);
    }
    run_ci(w, args, &[("GITHUB_ACTIONS", "true"), ("GITHUB_EVENT_PATH", event.map_or("", |_| path.to_str().unwrap()))])
}

fn run_ci(w: &Workspace, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let output = run_sdh(w.path(), &[&["ci", "signoffs"], args].concat(), envs);
    println!("実際: sdh ci signoffs {args:?} 終了コード={}\n{}{}", output.code, output.stdout, output.stderr);
    output
}

/// 誤りが無い。
fn assert_accepted(output: &Output) {
    assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (0, NO_PROBLEM, ""));
}

/// 誤りが want の「（ファイル、文の一部）」と、同じ数・同じ順で出る。
fn assert_rejected(output: &Output, want: &[(&str, &str)]) {
    let lines: Vec<&str> = output.stdout.lines().collect();
    assert_eq!((output.code, output.stderr.as_str(), lines.len()), (1, "", want.len()), "{lines:?}");
    for (line, (file, text)) in lines.iter().zip(want) {
        assert!(line.starts_with(&format!("[エラー] {file}  ")) && line.contains(text), "{line} に {file} と {text} が無い");
    }
}

/// by の人が確認した記録を用意し、committer の人がコミットする。コミットの ID を返す。
fn commit_record(c: &Confirming, kind: SignoffKind, name: &str, by: &str, committer: &str) -> String {
    c.signed(kind, name, by, "2026-01-01T01:00:00Z");
    c.commit_as(committer);
    c.0.git(&["rev-parse", "HEAD"])
}

/// 記録の by と違う人がコミットした、誤った審査の記録。
fn commit_wrong(c: &Confirming, name: &str) -> String {
    commit_record(c, SignoffKind::Examination, name, AUTHOR, APPROVER)
}

/// commit_wrong の誤りの文。
const WRONG_COMMITTER: &str = "記録の by（dev@example.com）と、記録をコミットした人（reviewer@example.com）が違います";
