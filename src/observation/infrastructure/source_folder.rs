//! ディスクの上のソース。

use std::path::{Path, PathBuf};

use crate::foundation::infrastructure::files;
use crate::observation::domain::source_files::{SourceFiles, VISUAL_DIR, is_skipped_folder};

/// 案件のルートの下のソースを読む。
#[derive(Debug, Clone)]
pub struct SourceFolder {
    root: PathBuf,
}

impl SourceFolder {
    pub fn new(root: &Path) -> SourceFolder {
        SourceFolder { root: root.to_path_buf() }
    }
}

impl SourceFiles for SourceFolder {
    fn candidates(&self) -> Vec<String> {
        files::walk(&self.root, &is_skipped_folder)
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(files::join(&self.root, path)).ok()
    }

    fn is_file(&self, path: &str) -> bool {
        files::join(&self.root, path).is_file()
    }

    fn visual_files(&self) -> Vec<String> {
        files::glob(&self.root, &format!("{VISUAL_DIR}/*.ndjson"))
    }
}
