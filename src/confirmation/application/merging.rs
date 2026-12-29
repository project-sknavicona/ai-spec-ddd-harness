//! git のマージの途中で、確認の記録を決まった内容に合わせる手続き（POL-0605-RECORD-MERGE）。

use std::path::Path;

use super::project::ConfirmedProject;
use crate::confirmation::domain::delegation::{Delegation, DelegationState};
use crate::confirmation::domain::record_merge::{MergeOutcome, MergedRecord, RecordMerge, Sides, UnreadableSide};
use crate::confirmation::infrastructure::record_files::RecordFiles;
use crate::foundation::infrastructure::{files, git};
use crate::specification::application::load::load;
use crate::verdict::domain::confirmed::SignoffKind;

/// 書き換えた記録と、決められなかった記録。
pub struct MergeReport {
    /// パスの順
    pub rewritten: Vec<(String, MergedRecord)>,
    pub unreadable: Vec<UnreadableSide>,
}

/// いちばん新しい委任と、使えるか。
pub struct LatestDelegation {
    /// 委任の記録を読めないか、委任が無ければ None
    pub delegation: Option<Delegation>,
    /// 記録を読めなくて分からなければ None
    pub state: Option<DelegationState>,
}

/// マージの途中の、すべての確認の記録の決まった内容。相手のコミットが 1 つのマージの途中でなければ None。
pub fn merge_outcome(root: &Path) -> Option<Result<MergeOutcome, String>> {
    let merge = git::merge_in_progress(root)?;
    let decide = || {
        let blobs = |commit: &str| git::blobs_under(root, commit, "spec");
        let base = merge.base.as_deref().map_or_else(|| Ok(Default::default()), blobs)?;
        let files = Sides { ours: blobs("HEAD")?, theirs: blobs(&merge.theirs)?, base };
        Ok(RecordMerge::new(files).decide(&|blob| git::run_bytes(root, &["cat-file", "blob", blob])))
    };
    Some(decide())
}

/// 決まった内容と違う記録を書き換える。git のインデックスは変えない。
pub fn apply_merge(root: &Path, outcome: MergeOutcome) -> Result<MergeReport, String> {
    let records = RecordFiles::new(root);
    let mut report = MergeReport { rewritten: vec![], unreadable: vec![] };
    for (path, merged) in outcome {
        let merged = match merged {
            Ok(merged) => merged,
            Err(unreadable) => {
                report.unreadable.extend(unreadable);
                continue;
            }
        };
        let current = std::fs::read(files::join(root, &path)).ok();
        let is_same = match (&current, &merged.blob) {
            (Some(content), Some(blob)) => git::is_blob(root, content, blob),
            (current, blob) => current.is_none() && blob.is_none(),
        };
        if is_same {
            continue;
        }
        match (&merged.composed, &merged.blob) {
            (Some(content), _) => records.restore(&path, content)?,
            (None, Some(blob)) => records.restore(&path, &git::run_bytes(root, &["cat-file", "blob", blob])?)?,
            (None, None) => records.remove(&path)?,
        }
        report.rewritten.push((path, merged));
    }
    // 組の記録には、同じ読めない記録が理由として付いている
    report.unreadable.sort();
    report.unreadable.dedup();
    Ok(report)
}

/// 今の作業フォルダーの記録から、いちばん新しい委任と、使えるかを求める。
pub fn latest_delegation(root: &Path) -> LatestDelegation {
    let records = RecordFiles::new(root);
    let Ok(delegations) = records.delegations() else { return LatestDelegation { delegation: None, state: None } };
    let Some(latest) = delegations.latest().cloned() else { return LatestDelegation { delegation: None, state: Some(DelegationState::None) } };
    if let Some(ended) = latest.ended_state() {
        return LatestDelegation { delegation: Some(latest), state: Some(ended) };
    }
    let state = load(root).ok().and_then(|loaded| {
        let kinds = [SignoffKind::Examination, SignoffKind::Approval];
        // 印のある委任の状態は、確認の記録によらない
        let is_readable = latest.is_until_completed() || latest.last_bundle(&loaded.spec).is_none_or(|last| kinds.iter().all(|kind| records.signoff(*kind, &last).is_ok()));
        is_readable.then(|| ConfirmedProject::new(&loaded).delegation_state())
    });
    LatestDelegation { delegation: Some(latest), state }
}
