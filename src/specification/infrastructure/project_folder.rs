//! ディスクの上の案件のフォルダー。

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::foundation::infrastructure::files;
use crate::specification::domain::project_files::{ProjectFiles, ReadError};

/// 案件のルートの下のファイルを読む。
#[derive(Debug, Clone)]
pub struct ProjectFolder {
    root: PathBuf,
}

impl ProjectFolder {
    pub fn new(root: &Path) -> ProjectFolder {
        ProjectFolder { root: root.to_path_buf() }
    }
}

impl ProjectFiles for ProjectFolder {
    fn exists(&self, path: &str) -> bool {
        files::join(&self.root, path).exists()
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, ReadError> {
        std::fs::read(files::join(&self.root, path)).map_err(|e| match e.kind() {
            ErrorKind::NotFound => ReadError::Missing(e.to_string()),
            _ => ReadError::Unreadable(e.to_string()),
        })
    }

    fn matching(&self, pattern: &str) -> Vec<String> {
        files::glob(&self.root, pattern)
    }

    fn under(&self, folder: &str) -> Vec<String> {
        files::walk(&files::join(&self.root, folder), &|_| false).into_iter().map(|path| format!("{folder}/{path}")).collect()
    }
}
