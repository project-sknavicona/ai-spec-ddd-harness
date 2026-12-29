//! git のマージの途中の状態。相手のコミットが 1 つのときだけ、記録と工程の規則に例外を設ける
//! （INV-0702-RECORDS・INV-0703-STAGE）。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::gate_inputs::{GateInputs, MergedContent};
use crate::foundation::infrastructure::files;
use crate::foundation::infrastructure::git::{self, MergeInProgress};
use crate::specification::domain::record_place::{ENVIRONMENTS_DIR, RECEIPTS_DIR};

/// git が、衝突の印も含めて自動で合わせた内容の木。
const AUTO_MERGE: &str = "AUTO_MERGE";

pub struct MergeState {
    root: PathBuf,
    merge: MergeInProgress,
    /// 確認の記録の、決まった内容
    pub records: BTreeMap<String, MergedContent>,
    /// 衝突したままのファイル
    unmerged: BTreeSet<String>,
    /// 衝突を直したファイル
    resolved: BTreeSet<String>,
}

impl MergeState {
    pub fn read(root: &Path, inputs: &dyn GateInputs) -> Option<MergeState> {
        let merge = git::merge_in_progress(root)?;
        let records = inputs.merged_records(root)?;
        Some(MergeState { root: root.to_path_buf(), merge, records, unmerged: git::unmerged_files(root), resolved: git::resolved_files(root) })
    }

    /// マージで衝突したファイルか。直した後のものを含む。
    pub fn had_conflict(&self, path: &str) -> bool {
        self.unmerged.contains(path) || self.resolved.contains(path)
    }

    /// 内容が、git が自動で合わせたままか。AUTO_MERGE が無ければ偽。
    pub fn is_as_git_left(&self, path: &str) -> bool {
        std::fs::read(files::join(&self.root, path)).is_ok_and(|content| git::same_as(&self.root, AUTO_MERGE, path, &content))
    }

    /// 衝突したままで、git が残した内容から変わっていないか。
    pub fn is_untouched_conflict(&self, path: &str) -> bool {
        self.unmerged.contains(path) && self.is_as_git_left(path)
    }

    /// 内容が、決まったブロブと同じか。
    pub fn is_decided(&self, path: &str, blob: Option<&str>) -> bool {
        match (std::fs::read(files::join(&self.root, path)), blob) {
            (Ok(content), Some(blob)) => git::is_blob(&self.root, &content, blob),
            (content, blob) => content.is_err() && blob.is_none(),
        }
    }

    /// 相手が削除し、自分の側は分かれた後に変えていないファイルか。
    pub fn is_deleted_by_theirs(&self, path: &str) -> bool {
        let base = self.merge.base.as_deref().and_then(|base| git::blob_at(&self.root, base, path));
        base.is_some() && git::blob_at(&self.root, &self.merge.theirs, path).is_none() && git::blob_at(&self.root, "HEAD", path) == base
    }

    /// 決まった内容があるか、相手だけが足したのに、作業フォルダーに無い記録。
    pub fn missing(&self) -> Vec<String> {
        let is_missing = |path: &str| !files::join(&self.root, path).exists();
        let decided = self.records.iter().filter(|(path, content)| matches!(content, MergedContent::Decided(Some(_))) && is_missing(path));
        let added = self.added_by_theirs().into_iter().filter(|path| is_missing(path));
        decided.map(|(path, _)| path.clone()).chain(added).collect()
    }

    /// 相手だけが足した受領証と環境の記録。自分の側が分かれた後に削除したものは含めない（手順で削除するため）。
    fn added_by_theirs(&self) -> Vec<String> {
        let is_in = |commit: &str, path: &str| git::blob_at(&self.root, commit, path).is_some();
        let theirs = [RECEIPTS_DIR, ENVIRONMENTS_DIR].into_iter().flat_map(|dir| git::blobs_under(&self.root, &self.merge.theirs, dir).unwrap_or_default().into_keys());
        theirs.filter(|path| !is_in("HEAD", path) && !self.merge.base.as_deref().is_some_and(|base| is_in(base, path))).collect()
    }
}
