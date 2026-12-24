//! デモのファイルのうち、サーバーと zip で公開するもの。`demo/` の外のファイルと台本は公開しない。

use std::path::Path;

use crate::foundation::infrastructure::files::{glob, join};
use crate::showcase::domain::page_url::public_demo_type;
use crate::specification::domain::record_place::DEMO_DIR;

/// zip に入れるファイルを探すパターン。
const PATTERNS: [&str; 6] =
    ["demo/*.html", "demo/audio/*/*.mp3", "demo/audio/*/*.wav", "demo/assets/*", "demo/assets/*/*", "demo/assets/*/*/*"];

/// `demo/` の中のファイルの Content-Type と中身。公開しないファイルか、読めなければ None。
pub fn demo_file(root: &Path, path: &str) -> Option<(&'static str, Vec<u8>)> {
    let content_type = public_demo_type(path)?;
    // シンボリックリンクは、案件の外を指していても、指す先を返す（0.9.19 と同じ動き）
    std::fs::read(join(root, &format!("{DEMO_DIR}/{path}"))).ok().map(|content| (content_type, content))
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

    /// 0.9.19 と同じ動き。公開するかは、リンクの名前だけで決まる。
    #[test]
    fn links_are_followed() {
        let folder = TempDir::new("sdh-demo-files-").unwrap();
        let root = folder.path();
        for path in ["outside.png", "demo/assets/a.png", "demo/product.yaml"] {
            write(&root.join(path), path).unwrap();
        }
        symlink("../../outside.png", root.join("demo/assets/out.png")).unwrap();
        symlink("a.png", root.join("demo/assets/script.yaml")).unwrap();
        symlink("none.png", root.join("demo/assets/broken.png")).unwrap();
        let found = |path: &str| demo_file(root, path).map(|(_, content)| String::from_utf8(content).unwrap());
        assert_eq!(found("assets/out.png").as_deref(), Some("outside.png"));
        for path in ["assets/script.yaml", "assets/broken.png", "../outside.png", "product.yaml", "assets", "none.png"] {
            assert_eq!(found(path), None, "{path}");
        }
        assert_eq!(all_demo_files(root).into_iter().map(|(path, _)| path).collect::<Vec<_>>(), ["assets/a.png", "assets/out.png"]);
    }
}
