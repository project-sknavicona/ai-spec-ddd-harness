//! 工程成果物に入るファイルと、そのハッシュ値。

use super::load::LoadedSpec;
use crate::foundation::infrastructure::git::converts_newlines;
use crate::specification::domain::bundle::{Bundle, BundleName};
use crate::specification::domain::content_digest::{ContentDigest, FileDigest};
use crate::specification::domain::project_files::ProjectFiles;

/// 工程成果物に入るファイルを求める。仕様に無い変更要求なら Err。
pub fn collect(loaded: &LoadedSpec, name: &BundleName) -> Result<Bundle, String> {
    Bundle::collect(&loaded.spec, name, &loaded.files())
}

/// 工程成果物に入るファイルの、今のハッシュ値。受容の記録の分は、確認（confirmation）が足す。
pub fn digests(loaded: &LoadedSpec, name: &BundleName) -> Result<Vec<FileDigest>, String> {
    let files = loaded.files();
    let converts = converts_newlines(&loaded.root);
    let digest = |path: String| match files.read(&path) {
        Ok(content) => Ok(FileDigest { digest: ContentDigest::of(&content, converts), path }),
        Err(e) => Err(e.to_string()),
    };
    collect(loaded, name)?.files.into_iter().map(digest).collect()
}
