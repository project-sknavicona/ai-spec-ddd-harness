//! 案件のファイルを読む手段の約束。ドメイン層はファイルに触れないので、読む手段を受け取って使う。
//! ディスクから読む実装は infrastructure の `ProjectFolder`、メモリーの中の実装は [`FilesInMemory`]。

use std::collections::BTreeMap;

use crate::foundation::domain::path::match_glob;

/// ファイルを読めなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// ファイルが無い
    Missing(String),
    /// あるが、読めない
    Unreadable(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (ReadError::Missing(reason) | ReadError::Unreadable(reason)) = self;
        f.write_str(reason)
    }
}

/// 案件のファイルを読む手段。パスは、案件のルートからの `/` 区切りの相対パス。
pub trait ProjectFiles {
    /// ファイルかフォルダーがあるか。
    fn exists(&self, path: &str) -> bool;
    /// 中身を読む。
    fn read(&self, path: &str) -> Result<Vec<u8>, ReadError>;
    /// パターン（`spec/*/model.yaml` の形）に当てはまるもの。パスの順。
    fn matching(&self, pattern: &str) -> Vec<String>;
    /// フォルダーの中（下の階層も含む）のすべてのファイル。
    fn under(&self, folder: &str) -> Vec<String>;
}

/// メモリーの中のファイル。git から取り出した中身や、テストで使う。
#[derive(Debug, Clone, Default)]
pub struct FilesInMemory(pub BTreeMap<String, Vec<u8>>);

impl FilesInMemory {
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> FilesInMemory {
        FilesInMemory(files.into_iter().map(|(path, content)| (path.to_string(), content.as_bytes().to_vec())).collect())
    }
}

impl ProjectFiles for FilesInMemory {
    fn exists(&self, path: &str) -> bool {
        self.0.contains_key(path) || !self.under(path).is_empty()
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, ReadError> {
        self.0.get(path).cloned().ok_or_else(|| ReadError::Missing(format!("{path} がありません")))
    }

    fn matching(&self, pattern: &str) -> Vec<String> {
        self.0.keys().filter(|path| match_glob(pattern, path)).cloned().collect()
    }

    fn under(&self, folder: &str) -> Vec<String> {
        self.0.keys().filter(|path| path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))).cloned().collect()
    }
}
