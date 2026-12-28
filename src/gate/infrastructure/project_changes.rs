//! 案件のファイルの変化：いつ書かれたか、最後のコミットと同じか、記録が削除されたか。

use std::path::Path;
use std::time::SystemTime;

use crate::foundation::infrastructure::{files, git};
use crate::observation::domain::code_scope::is_in_scope;
use crate::observation::domain::source_files::is_skipped_folder;
use crate::specification::domain::field::FieldCode;
use crate::specification::domain::record_place::{ENVIRONMENTS_DIR, RECEIPTS_DIR, is_write_protected};

/// 案件のルートの下のファイル。パスは、ルートからの相対パス。
pub struct ProjectChanges<'a> {
    pub root: &'a Path,
}

impl ProjectChanges<'_> {
    /// 検査範囲のコード。パスの順。
    pub fn code_files(&self, code: &FieldCode) -> Vec<String> {
        let mut found = files::walk(self.root, &is_skipped_folder);
        found.retain(|path| is_in_scope(code, path));
        found.sort();
        found
    }

    /// フォルダーの中のすべてのファイル。
    pub fn files_under(&self, folder: &str) -> Vec<String> {
        files::walk(&files::join(self.root, folder), &|_| false).into_iter().map(|path| format!("{folder}/{path}")).collect()
    }

    /// 更新時刻が at より後か。
    pub fn is_written_after(&self, path: &str, at: SystemTime) -> bool {
        std::fs::metadata(files::join(self.root, path)).and_then(|m| m.modified()).is_ok_and(|modified| modified > at)
    }

    /// 内容が、最後のコミットと同じか。
    pub fn is_same_as_commit(&self, path: &str) -> bool {
        std::fs::read(files::join(self.root, path)).is_ok_and(|content| git::same_as_head(self.root, path, &content))
    }

    /// 最後のコミットにあって、今は無い記録。git が無ければ空。
    pub fn deleted_records(&self) -> Vec<String> {
        let options = ["diff", "--name-only", "--no-renames", "--relative", "-z", "--diff-filter=D", "HEAD", "--"];
        let command = [&options[..], &["spec", RECEIPTS_DIR, ENVIRONMENTS_DIR]].concat();
        let listed = git::run(self.root, &command).unwrap_or_default();
        listed.split('\0').filter(|path| is_write_protected(path)).map(str::to_string).collect()
    }
}
