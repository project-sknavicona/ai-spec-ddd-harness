//! デモのファイルのうち、サーバーと zip で公開するもの。`demo/` の外のファイルと台本は公開しない。

use std::path::{Path, PathBuf};

use crate::foundation::domain::path::base;
use crate::foundation::infrastructure::files::{glob, join};
use crate::showcase::domain::page_url::public_demo_type;
use crate::specification::domain::record_place::DEMO_DIR;

/// zip に入れるファイルを探すパターン。
const PATTERNS: [&str; 6] =
    ["demo/*.html", "demo/audio/*/*.mp3", "demo/audio/*/*.wav", "demo/assets/*", "demo/assets/*/*", "demo/assets/*/*/*"];

/// `demo/` の中のファイルの Content-Type と中身。公開しないファイルか、読めなければ None。
///
/// シンボリックリンクは、指す先も `demo/` の中の公開してよいファイルのときだけ返す。
/// 認証の無いサーバーから、案件の外のファイルが見えるのを防ぐ。
pub fn demo_file(root: &Path, path: &str) -> Option<(&'static str, Vec<u8>)> {
    let content_type = public_demo_type(path)?;
    let folder = file_inside(root, DEMO_DIR)?;
    let file = file_inside(&folder, path)?;
    if !file.is_file() || public_demo_type(base(file.to_str()?)).is_none() {
        return None;
    }
    std::fs::read(file).ok().map(|content| (content_type, content))
}

/// フォルダーの中の場所。シンボリックリンクをたどった先が、フォルダーの外なら None。
pub(super) fn file_inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let folder = folder.canonicalize().ok()?;
    join(&folder, path).canonicalize().ok().filter(|found| found.starts_with(&folder))
}

/// zip に入れるデモのファイル。`demo/` からのパスと中身を、パスの順に返す。
pub fn all_demo_files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut paths: Vec<String> = PATTERNS.iter().flat_map(|pattern| glob(root, pattern)).collect();
    paths.sort();
    paths.dedup();
    let read = |path: String| {
        let inside = path.strip_prefix("demo/")?;
        demo_file(root, inside).map(|(_, content)| (inside.to_string(), content))
    };
    paths.into_iter().filter_map(read).collect()
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::foundation::infrastructure::files::write;
    use crate::foundation::infrastructure::temp_dir::TempDir;

    #[test]
    fn link_is_followed_only_inside_demo() {
        let folder = TempDir::new("sdh-demo-files-").unwrap();
        let root = folder.path();
        for path in ["secret.png", "demo/assets/a.png", "demo/product.yaml"] {
            write(&root.join(path), path).unwrap();
        }
        symlink("../../secret.png", root.join("demo/assets/out.png")).unwrap();
        symlink("../product.yaml", root.join("demo/assets/script.png")).unwrap();
        symlink("a.png", root.join("demo/assets/in.png")).unwrap();
        symlink("..", root.join("demo/up")).unwrap();
        let found = |path: &str| demo_file(root, path).map(|(_, content)| String::from_utf8(content).unwrap());
        assert_eq!(found("assets/in.png").as_deref(), Some("demo/assets/a.png"));
        for path in ["assets/out.png", "assets/script.png", "up/secret.png", "assets", "none.png"] {
            assert_eq!(found(path), None, "{path}");
        }
        // demo/ そのものが、案件の外を指していても返さない
        let other = TempDir::new("sdh-demo-files-").unwrap();
        symlink(root.join("demo"), other.path().join("demo")).unwrap();
        assert_eq!(demo_file(other.path(), "assets/a.png"), None);
        assert_eq!(all_demo_files(root).into_iter().map(|(path, _)| path).collect::<Vec<_>>(), ["assets/a.png", "assets/in.png"]);
    }
}
