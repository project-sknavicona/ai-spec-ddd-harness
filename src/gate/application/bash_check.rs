//! Bash の実行の後の検査：コマンドの文字列からは分からない書き込みと削除を見つける。

use std::collections::BTreeSet;

use super::gate_inputs::MergedContent;
use super::hook_project::HookProject;
use crate::foundation::infrastructure::clock;
use crate::gate::domain::bash_start::BashStart;
use crate::gate::domain::hook_decision::joined;
use crate::gate::domain::record_guard;
use crate::gate::infrastructure::project_changes::ProjectChanges;
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::record_place::{ENVIRONMENTS_DIR, RECEIPTS_DIR};

/// AI に求める、違反の直し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Remedy {
    /// 書き換えを元に戻す
    Restore,
    /// マージの途中の記録を、sdh merge-records で合わせる
    Merge,
    /// 内容を決められない記録を、人に直してもらう
    AskPerson,
}

impl Remedy {
    /// 差し戻しの理由の、始めの文。違反の一覧の前に置く。
    fn lead(self) -> &'static str {
        match self {
            Remedy::Restore => {
                "Bash で、書いてはならない時点のファイルを書き換えました。書き換えを元に戻し（git checkout などで）、必要な審査・承認を人に頼んでから書いてください："
            }
            Remedy::Merge => "Bash の実行の後、確認の記録が、マージで決まる内容と違います。マージの途中の確認の記録は、sdh merge-records で合わせてください：",
            Remedy::AskPerson => "Bash で、内容を決められない確認の記録を書き換えました。読めない記録があるので、人に直してもらってください：",
        }
    }
}

/// 規則に反する書き込みか削除 1 件。
struct Violation {
    remedy: Remedy,
    reason: String,
}

/// 実行の前に、開始時刻と、その時点で無くなっている記録を残す。残せなくても、実行は止めない。
pub fn mark_start(project: &HookProject) {
    project.log().write_bash_start(&|| {
        let at = clock::now_rfc3339_nanos();
        BashStart::text(&at, &missing_records(project))
    });
}

/// 実行の間に、規則に反する書き込みか削除があれば、取り消しを求める理由。
pub fn refusal(project: &HookProject) -> Option<String> {
    let start = project.log().read_bash_start().and_then(|text| BashStart::read(&text))?;
    let violations = violations(project, &start)?;
    let text = |remedy: Remedy| {
        let reasons: Vec<String> = violations.iter().filter(|v| v.remedy == remedy).map(|v| v.reason.clone()).collect();
        (!reasons.is_empty()).then(|| format!("{}{}", remedy.lead(), joined(reasons)))
    };
    let texts: Vec<String> = [Remedy::Restore, Remedy::Merge, Remedy::AskPerson].into_iter().filter_map(text).collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

/// あるはずなのに無い記録。最後のコミットにあったものと、マージの途中なら、決まった内容のあるものと、相手だけが足したもの。
fn missing_records(project: &HookProject) -> Vec<String> {
    let deleted = ProjectChanges { root: &project.root }.deleted_records();
    let Some(merge) = project.merging() else { return deleted };
    let is_expected = |path: &String| match merge.records.get(path) {
        Some(MergedContent::Decided(blob)) => blob.is_none(),
        // 決められないのは合議の内容で、同じ組の AI レビューを相手が削除したことは分かる
        Some(MergedContent::Undecided(_)) => record_guard::is_written_by_ai_command(path) && merge.is_deleted_by_theirs(path),
        None => merge.is_deleted_by_theirs(path),
    };
    let missing: BTreeSet<String> = deleted.into_iter().filter(|path| !is_expected(path)).chain(merge.missing()).collect();
    missing.into_iter().collect()
}

/// 規則に反する削除と書き込み。仕様を読めなければ None。
fn violations(project: &HookProject, start: &BashStart) -> Option<Vec<Violation>> {
    let loaded = project.loaded()?;
    let changes = ProjectChanges { root: &project.root };
    let deleted = missing_records(project).into_iter().filter(|path| !start.deleted.contains(path));
    let mut violations: Vec<Violation> = deleted.map(|path| deletion(project, &path)).collect();
    let code = loaded.spec.field.as_ref().and_then(|f| f.value.code.as_ref());
    let mut candidates = code.map(|code| changes.code_files(code)).unwrap_or_default();
    candidates.extend(["spec", RECEIPTS_DIR, ENVIRONMENTS_DIR].iter().flat_map(|dir| changes.files_under(dir)));
    let written = candidates.into_iter().filter(|path| changes.is_written_after(path, start.at));
    violations.extend(written.filter_map(|path| writing(project, loaded, &changes, &path)));
    Some(violations)
}

/// 記録 path の削除の違反。
fn deletion(project: &HookProject, path: &str) -> Violation {
    let reason = record_guard::deletion_refusal(path);
    match project.merging().and_then(|merge| merge.records.get(path)) {
        Some(MergedContent::Decided(_)) => Violation { remedy: Remedy::Merge, reason },
        Some(MergedContent::Undecided(unreadable)) => Violation { remedy: Remedy::AskPerson, reason: format!("{reason}（{unreadable}）") },
        None => Violation { remedy: Remedy::Restore, reason },
    }
}

/// 実行の間に書かれた path の違反。規則に反していなければ None。
fn writing(project: &HookProject, loaded: &LoadedSpec, changes: &ProjectChanges, path: &str) -> Option<Violation> {
    let restore = |reason| Violation { remedy: Remedy::Restore, reason };
    let refusal = record_guard::write_refusal(path).filter(|_| !record_guard::is_written_by_ai_command(path));
    let merged = refusal.as_ref().and_then(|_| project.merging()).and_then(|merge| Some((merge, merge.records.get(path)?)));
    if let (Some(reason), Some((merge, MergedContent::Decided(blob)))) = (&refusal, merged) {
        // どちらかの側にそろえるだけでも、委任や回数が消えるので、最後のコミットと同じでも調べる
        let is_allowed = merge.is_decided(path, blob.as_deref()) || merge.is_untouched_conflict(path);
        return (!is_allowed).then(|| Violation { remedy: Remedy::Merge, reason: reason.clone() });
    }
    // 最後のコミットと同じ内容なら、書き込みを取り消した後なので対象にしない
    if changes.is_same_as_commit(path) || record_guard::is_written_by_ai_command(path) {
        return None;
    }
    let Some(reason) = refusal else {
        let refusal = project.stage_refusal(path)?;
        return (!project.merging().is_some_and(|merge| merge.is_as_git_left(path))).then(|| restore(refusal));
    };
    if merged.is_some_and(|(merge, _)| merge.is_untouched_conflict(path)) || project.inputs.is_panel_record(loaded, path) {
        return None;
    }
    Some(match (merged, project.inputs.unreadable_record(loaded, path)) {
        (Some((_, MergedContent::Undecided(unreadable))), _) => Violation { remedy: Remedy::AskPerson, reason: format!("{reason}（{unreadable}）") },
        (_, Some(unreadable)) => restore(format!("{reason}（{unreadable}）")),
        (_, None) => restore(reason),
    })
}
