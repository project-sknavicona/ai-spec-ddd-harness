//! 審査・承認を取り消す手続き。仕様は読まず、記録と git の履歴だけを使う。

use std::path::Path;

use crate::confirmation::domain::resolution::ResolutionRecords;
use crate::confirmation::domain::undo::{UndoFile, UndoPlan, newest};
use crate::confirmation::infrastructure::record_files::{RecordFiles, named_file};
use crate::confirmation::infrastructure::record_history::{is_git_repository, previous_record};
use crate::specification::domain::record_place::PANELS_DIR;

/// いちばん新しい確認を取り消す計画を作る。記録が 1 つも無ければ None。
pub fn plan_undo(root: &Path) -> Result<Option<UndoPlan>, String> {
    let records = RecordFiles::new(root);
    let signoffs = records.all_signoffs()?;
    let Some(newest) = newest(&signoffs) else { return Ok(None) };
    let (at, by) = (newest.at.clone(), newest.by.clone());
    if !is_git_repository(root) {
        return Err("git のリポジトリではないので、前の記録を取り出せません".into());
    }
    let same_time = signoffs.into_iter().filter(|(_, record)| record.at == at);
    let undo_file = |(path, current): (String, _)| previous_record(root, &path).map(|previous| UndoFile { path, current, previous });
    let files = same_time.map(undo_file).collect::<Result<_, _>>()?;
    let count = |(path, entries): (String, ResolutionRecords)| (path, entries.left_by_signoff_at(&at));
    let resolutions = records.all_resolutions()?.into_iter().map(count).filter(|(_, count)| *count > 0).collect();
    Ok(Some(UndoPlan { at, by, files, resolutions }))
}

/// 計画のとおりに戻す。書くか削除したファイルのパスを返す。
pub fn apply_undo(root: &Path, plan: &UndoPlan) -> Result<Vec<String>, String> {
    let records = RecordFiles::new(root);
    for file in &plan.files {
        match &file.previous {
            Some(previous) => records.restore(&file.path, &previous.content)?,
            None => records.remove(&file.path)?,
        }
    }
    for (path, mut entries) in records.all_resolutions()?.into_iter().filter(|(path, _)| plan.resolutions.iter().any(|(p, _)| p == path)) {
        entries.remove_left_by_signoff_at(&plan.at);
        records.rewrite_resolutions(&path, &entries)?;
    }
    Ok(plan.files.iter().map(|f| f.path.clone()).chain(plan.resolutions.iter().map(|(path, _)| path.clone())).collect())
}

/// 取り消せる人。合議で書いた記録は、AI に任せた人。分からなければ空。
pub fn owner_of(root: &Path, plan: &UndoPlan) -> String {
    let records = RecordFiles::new(root);
    let panel = |file: &UndoFile| records.panel_at(&named_file(PANELS_DIR, &file.current.bundle)).ok().flatten();
    let panels: Vec<_> = plan.files.iter().filter_map(panel).collect();
    plan.owner(records.delegations().ok().as_ref(), &panels).to_string()
}
