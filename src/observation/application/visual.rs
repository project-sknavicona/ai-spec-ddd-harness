//! AI の目視を読む。

use std::path::Path;

use crate::observation::domain::code_scope::CodeScope;
use crate::observation::domain::source_files::SourceFiles;
use crate::observation::domain::visual_entry::{VisualEntry, read_entries, read_entries_of};
use crate::observation::domain::visual_plan::{VisualTask, visual_plan};
use crate::observation::infrastructure::source_folder::SourceFolder;
use crate::specification::application::load::LoadedSpec;

/// 案件のすべての目視を検査する。
pub fn entries(root: &Path) -> Vec<VisualEntry> {
    read_entries(&SourceFolder::new(root))
}

/// 1 つの目視のファイル（root からの相対パス）を検査する。
pub fn entries_of(root: &Path, file: &str) -> Vec<VisualEntry> {
    read_entries_of(&SourceFolder::new(root), file)
}

/// 目視をする部分。
pub fn plan(loaded: &LoadedSpec) -> Vec<VisualTask> {
    let sources = SourceFolder::new(&loaded.root);
    let code = loaded.spec.field.as_ref().and_then(|f| f.value.code.as_ref());
    let readers = code.map_or(&[][..], |c| &c.readers);
    visual_plan(&sources, &CodeScope::of(code, &sources), readers, &read_entries(&sources))
}

/// 目視のファイルと、その中の目視の件数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualFile {
    pub path: String,
    /// 空でない行の数。UTF-8 として読めなければ 0
    pub entries: usize,
}

/// 目視のファイルごとの件数。パスの順。
pub fn files(root: &Path) -> Vec<VisualFile> {
    let sources = SourceFolder::new(root);
    let count = |path: &str| {
        let text = sources.read(path).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
        text.lines().filter(|line| !line.trim().is_empty()).count()
    };
    sources.visual_files().into_iter().map(|path| VisualFile { entries: count(&path), path }).collect()
}
