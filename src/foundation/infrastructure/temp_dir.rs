//! 一時フォルダー。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 一時フォルダー。値が使われなくなると、中身ごと消える。
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    /// OS の一時フォルダーの中に、prefix で始まる名前の新しいフォルダーを作る。
    pub fn new(prefix: &str) -> std::io::Result<TempDir> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let base = std::env::temp_dir();
        // 同じ名前があれば、番号を変えて作り直す
        (0..100)
            .map(|i| base.join(format!("{prefix}{}-{nanos}-{i}", std::process::id())))
            .find(|p| std::fs::create_dir(p).is_ok())
            .map(TempDir)
            .ok_or_else(|| std::io::Error::other("一時フォルダーを作れません"))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_when_dropped() {
        let (a, b) = (TempDir::new("sdh-t-").unwrap(), TempDir::new("sdh-t-").unwrap());
        assert_ne!(a.path(), b.path());
        std::fs::write(a.path().join("f"), "x").unwrap();
        let path = a.path().to_path_buf();
        drop(a);
        assert!(!path.exists() && b.path().is_dir());
    }
}
