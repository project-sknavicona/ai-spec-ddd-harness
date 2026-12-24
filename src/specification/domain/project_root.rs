//! 案件のルートの探し方。

use std::path::{Path, PathBuf};

/// sdh の仕様だと分かるファイル。
const MARKERS: [&str; 2] = ["spec/harness.yaml", "spec/field.yaml"];

/// from から上の階層にたどって、案件のルートを探す。sdh の仕様のファイルがあるフォルダーを先に探し、無ければ
/// spec/ のあるフォルダーにする。spec/ はテストの置き場などにも使う名前なので、途中の別の spec/ をルートと間違えないため。
pub fn find_root(from: &Path, is_file: &dyn Fn(&Path) -> bool, is_folder: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let with_marker = from.ancestors().find(|dir| MARKERS.iter().any(|marker| is_file(&dir.join(marker))));
    with_marker.or_else(|| from.ancestors().find(|dir| is_folder(&dir.join("spec")))).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearer_spec_folder_is_not_the_root() {
        let is_file = |p: &Path| p == Path::new("/w/spec/field.yaml");
        let is_folder = |p: &Path| p == Path::new("/w/app/spec") || p == Path::new("/w/spec");
        let from = Path::new("/w/app/src");
        assert_eq!(find_root(from, &is_file, &is_folder), Some(PathBuf::from("/w")));
        assert_eq!(find_root(from, &|_| false, &is_folder), Some(PathBuf::from("/w/app")));
        assert_eq!(find_root(from, &|_| false, &|_| false), None);
    }
}
