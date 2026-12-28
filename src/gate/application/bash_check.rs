//! Bash の実行の後の検査：コマンドの文字列からは分からない書き込みと削除を見つける。

use super::hook_project::HookProject;
use crate::foundation::infrastructure::clock;
use crate::gate::domain::bash_start::BashStart;
use crate::gate::domain::hook_decision::joined;
use crate::gate::domain::record_guard;
use crate::gate::infrastructure::project_changes::ProjectChanges;
use crate::specification::domain::record_place::{ENVIRONMENTS_DIR, RECEIPTS_DIR};

/// 実行の前に、開始時刻と、その時点で無くなっている記録を残す。残せなくても、実行は止めない。
pub fn mark_start(project: &HookProject) {
    let changes = ProjectChanges { root: &project.root };
    project.log().write_bash_start(&|| {
        let at = clock::now_rfc3339_nanos();
        BashStart::text(&at, &changes.deleted_records())
    });
}

/// 実行の間に、規則に反する書き込みか削除があれば、取り消しを求める理由。
pub fn refusal(project: &HookProject) -> Option<String> {
    let start = project.log().read_bash_start().and_then(|text| BashStart::read(&text))?;
    let reasons = violations(project, &start)?;
    (!reasons.is_empty()).then(|| {
        format!(
            "Bash で、書いてはならない時点のファイルを書き換えました。書き換えを元に戻し（git checkout などで）、必要な審査・承認を人に頼んでから書いてください：{}",
            joined(reasons)
        )
    })
}

/// 規則に反する削除と書き込みの理由。仕様を読めなければ None。
fn violations(project: &HookProject, start: &BashStart) -> Option<Vec<String>> {
    let loaded = project.loaded()?;
    let changes = ProjectChanges { root: &project.root };
    let deleted = changes.deleted_records().into_iter().filter(|path| !start.deleted.contains(path));
    let mut reasons: Vec<String> = deleted.map(|path| record_guard::deletion_refusal(&path)).collect();
    let code = loaded.spec.field.as_ref().and_then(|f| f.value.code.as_ref());
    let mut candidates = code.map(|code| changes.code_files(code)).unwrap_or_default();
    candidates.extend(["spec", RECEIPTS_DIR, ENVIRONMENTS_DIR].iter().flat_map(|dir| changes.files_under(dir)));
    // 最後のコミットと同じ内容なら、書き込みを取り消した後なので対象にしない
    let written = candidates.into_iter().filter(|path| changes.is_written_after(path, start.at) && !changes.is_same_as_commit(path));
    reasons.extend(written.filter_map(|path| match record_guard::write_refusal(&path) {
        Some(_) if record_guard::is_written_by_ai_command(&path) || project.inputs.is_panel_record(loaded, &path) => None,
        Some(reason) => Some(match project.inputs.unreadable_record(loaded, &path) {
            Some(unreadable) => format!("{reason}（{unreadable}）"),
            None => reason,
        }),
        None => project.stage_refusal(&path),
    }));
    Some(reasons)
}
