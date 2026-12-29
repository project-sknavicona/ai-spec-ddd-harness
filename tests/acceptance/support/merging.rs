//! 2 つのブランチで別々に変えた案件を、git のマージの途中にする。
//! 自分の側は main、相手の側は other。

use std::process::Command;

use sdh::confirmation::domain::delegation::{Delegation, DelegationRecords};
use sdh::confirmation::infrastructure::record_files::RecordFiles;

use super::Workspace;

pub const DELEGATIONS: &str = "spec/delegations.yaml";

/// 案件を変える処理。
pub type Change<'a> = &'a dyn Fn(&Workspace);

/// 何も変えない。
pub fn nothing(_: &Workspace) {}

/// 今の内容をコミットしてから、ours は main に、theirs は other にコミットする。main を取り出して終わる。
pub fn diverged(w: &Workspace, ours: Change, theirs: Change) {
    w.commit_all("分かれる前");
    w.git(&["branch", "other"]);
    ours(w);
    w.commit_all("自分の側");
    w.git(&["checkout", "-q", "other"]);
    theirs(w);
    w.commit_all("相手の側");
    w.git(&["checkout", "-q", "main"]);
}

/// other のマージを始め、コミットの前で止める。衝突しても失敗にしない。
pub fn start_merge(w: &Workspace) {
    let args = ["merge", "--no-commit", "--no-ff", "--allow-unrelated-histories", "other"];
    let out = Command::new("git").arg("-C").arg(w.path()).args(args).output().expect("git を実行できません");
    println!("実際: git merge 終了コード={:?}\n{}", out.status.code(), String::from_utf8_lossy(&out.stdout));
    assert!(w.join(".git/MERGE_HEAD").exists(), "マージの途中になっていません: {}", String::from_utf8_lossy(&out.stderr));
}

/// 相手のコミットを 2 つにする。
pub fn add_second_head(w: &Workspace) {
    let heads = w.read(".git/MERGE_HEAD") + &w.git(&["rev-parse", "HEAD~1"]) + "\n";
    w.write(".git/MERGE_HEAD", heads);
}

/// 委任 1 件。日時は 2026-01 の day 日。
pub fn delegation(story: &str, day: u32) -> Delegation {
    Delegation::new(story, false, "owner@example.com", &on(day))
}

/// 2026-01 の day 日の日時。
pub fn on(day: u32) -> String {
    format!("2026-01-{day:02}T00:00:00Z")
}

pub fn write_delegations(w: &Workspace, delegations: &[Delegation]) {
    let records = DelegationRecords { delegations: delegations.to_vec(), ..DelegationRecords::default() };
    RecordFiles::new(w.path()).save_delegations(&records).unwrap();
}

/// 作業フォルダーの委任の、ストーリーと日。
pub fn delegated(w: &Workspace) -> Vec<Delegation> {
    let found = RecordFiles::new(w.path()).delegations().unwrap().delegations;
    println!("実際: 委任={found:?}");
    found
}

/// 合議の記録。result は `approved` か `rejected`。note で、内容だけを変えられる。
pub fn panel_text(bundle: &str, result: &str, round: i64, note: &str) -> String {
    format!("format: sdh/panel@1\nbundle: {bundle}\nstory: STORY-0001\nround: {round}\nresult: {result}\ntool_version: \"{note}\"\n")
}
