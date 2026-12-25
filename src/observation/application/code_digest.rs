//! 検査範囲のコード全体のハッシュ値を求める。

use std::collections::BTreeSet;

use crate::foundation::infrastructure::git;
use crate::observation::domain::code_digest::CodeDigest;
use crate::observation::domain::code_scope::CodeScope;
use crate::observation::domain::source_files::SourceFiles;
use crate::observation::infrastructure::source_folder::SourceFolder;
use crate::specification::application::load::LoadedSpec;

/// 検査範囲のコード全体のハッシュ値。field.yaml に code が無ければ None。
///
/// .gitignore で外したもの（ビルドで作るファイルなど）は、取り出した環境ごとに違うので含めない。
/// 読めないファイルは、空のファイルとして数える。
pub fn code_digest(loaded: &LoadedSpec) -> Option<CodeDigest> {
    let code = loaded.spec.field.as_ref()?.value.code.as_ref()?;
    let root = &loaded.root;
    let sources = SourceFolder::new(root);
    let ignored = git::run(root, &["ls-files", "-z", "--others", "--ignored", "--exclude-standard"]).unwrap_or_default();
    let ignored: BTreeSet<&str> = ignored.split('\0').collect();
    let scope = CodeScope::of(Some(code), &sources);
    let files = scope.files().iter().filter(|path| !ignored.contains(path.as_str()));
    let blob = |path: &String| (path.clone(), git::file_blob_id(root, &sources.read(path).unwrap_or_default()));
    Some(CodeDigest::of(files.map(blob)))
}
