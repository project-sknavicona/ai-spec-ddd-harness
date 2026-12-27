//! go のテストのファイルの、パッケージのパス。

use std::path::Path;

use crate::foundation::infrastructure::files;
use crate::observation::domain::reading::go::module_path;

/// file のパッケージのパス。いちばん近い go.mod の module と、そこからのフォルダーをつなぐ。go.mod が無ければ空。
/// file は、案件のルートからの相対パス。
pub fn package_of(root: &Path, file: &str) -> String {
    let folders: Vec<&str> = file.split('/').collect();
    let folders = &folders[..folders.len() - 1];
    for depth in (0..=folders.len()).rev() {
        let go_mod = [&folders[..depth], &["go.mod"]].concat().join("/");
        let Ok(content) = std::fs::read(files::join(root, &go_mod)) else { continue };
        let module = module_path(&String::from_utf8_lossy(&content));
        return if module.is_empty() { module } else { [&[module.as_str()], &folders[depth..]].concat().join("/") };
    }
    String::new()
}
