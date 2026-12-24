//! 案件のルートを探す。

use std::path::{Path, PathBuf};

use crate::specification::domain::project_root::find_root;

/// フォルダー from（空なら、今いるフォルダー）から上の階層にたどって、案件のルートを探す。
pub fn find_project_root(from: &str) -> Option<PathBuf> {
    let from = if from.is_empty() { std::env::current_dir().ok()? } else { PathBuf::from(from) };
    find_root(&from, &Path::is_file, &Path::is_dir)
}
