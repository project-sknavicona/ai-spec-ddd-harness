//! ソースを読む手段の約束。ドメイン層はファイルに触れないので、読む手段を受け取って使う。
//! ディスクから読む実装は infrastructure の `SourceFolder`、メモリーの中の実装は [`SourcesInMemory`]。

use std::collections::BTreeMap;

/// 案件のソースを読む手段。パスは、案件のルートからの `/` 区切りの相対パス。
pub trait SourceFiles {
    /// 検査範囲の候補になるファイル。名前が `.` で始まるフォルダーと、ルートの spec フォルダーの中は除く。
    fn candidates(&self) -> Vec<String>;
    /// 中身。無いか、読めなければ None。
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    /// ファイルがあるか（フォルダーは数えない）。
    fn is_file(&self, path: &str) -> bool;
    /// AI の目視のファイル（`.sdh/visual/` の直下の `.ndjson`）。パスの順。
    fn visual_files(&self) -> Vec<String>;
}

/// 検査範囲の候補を探すときに、中に入らないフォルダーか。
pub fn is_skipped_folder(path: &str) -> bool {
    path == "spec" || path.rsplit('/').next().is_some_and(|name| name.starts_with('.'))
}

/// 目視を置くフォルダー（案件のルートからの相対パス）。
pub const VISUAL_DIR: &str = ".sdh/visual";

/// メモリーの中のソース。テストで使う。
#[derive(Debug, Clone, Default)]
pub struct SourcesInMemory(pub BTreeMap<String, Vec<u8>>);

impl SourcesInMemory {
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> SourcesInMemory {
        SourcesInMemory(files.into_iter().map(|(path, text)| (path.to_string(), text.as_bytes().to_vec())).collect())
    }
}

impl SourceFiles for SourcesInMemory {
    fn candidates(&self) -> Vec<String> {
        let in_skipped = |path: &str| path.match_indices('/').any(|(i, _)| is_skipped_folder(&path[..i]));
        self.0.keys().filter(|path| !in_skipped(path)).cloned().collect()
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }

    fn is_file(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }

    fn visual_files(&self) -> Vec<String> {
        let is_visual = |path: &&String| {
            path.strip_prefix(VISUAL_DIR).and_then(|rest| rest.strip_prefix('/')).is_some_and(|name| !name.contains('/') && name.ends_with(".ndjson"))
        };
        self.0.keys().filter(is_visual).cloned().collect()
    }
}
