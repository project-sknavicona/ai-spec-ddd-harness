//! git の履歴にある、前の記録。

use std::path::Path;

use crate::confirmation::domain::signoff::Signoff;
use crate::confirmation::domain::undo::{PreviousRecord, previous_version};
use crate::foundation::domain::yaml_decode::from_str;
use crate::foundation::infrastructure::{files, git};

pub fn is_git_repository(root: &Path) -> bool {
    git::run(root, &["rev-parse", "--git-dir"]).is_ok()
}

/// 今の記録の 1 つ前の記録を、git の履歴から取り出す。履歴に前の記録が無ければ None。
/// 履歴が途中までしか無く、前の記録があるかを確認できなければ Err。
pub fn previous_record(root: &Path, rel: &str) -> Result<Option<PreviousRecord>, String> {
    let current = std::fs::read(files::join(root, rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    let log = git::run(root, &["log", "--format=%H", "--", rel]).map_err(|e| format!("git から {rel} の履歴を読めません: {e}"))?;
    let commits: Vec<&str> = log.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let versions = commits.iter().map(|commit| git::file_at(root, commit, rel)).collect::<Result<Vec<_>, _>>()?;
    let at = previous_version(&versions, &current);
    match versions.into_iter().nth(at) {
        Some(Some(content)) => {
            let record: Signoff = from_str(&String::from_utf8_lossy(&content)).map_err(|e| format!("{} の {rel} を読めません: {e}", commits[at]))?;
            Ok(Some(PreviousRecord { content, record }))
        }
        None if git::is_shallow(root) => Err(format!(
            "git の履歴が途中までしか無い（浅い clone）ので、{rel} の前の記録があるかを確認できません。git fetch --unshallow で全部の履歴を取ってから、やり直してください"
        )),
        // 履歴の始まりか、そのコミットで消えていた
        _ => Ok(None),
    }
}
