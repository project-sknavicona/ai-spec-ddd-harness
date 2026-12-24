//! 仕様のファイルを、この sdh が読める形式の版に移す。

use std::path::Path;

use crate::foundation::infrastructure::files;
use crate::specification::domain::migration::{Migration, migrate};
use crate::specification::domain::project_files::ProjectFiles;
use crate::specification::infrastructure::project_folder::ProjectFolder;

/// spec/ の YAML を、パスの順に 1 つずつ移す。dry_run なら書き換えない。
/// 今の版でないファイルごとに、パスと結果を on_file に渡す。on_file が偽を返すと、そこで止まる。書けなければ Err。
pub fn migrate_all(root: &Path, dry_run: bool, on_file: &mut dyn FnMut(&str, &Migration) -> bool) -> std::io::Result<()> {
    let folder = ProjectFolder::new(root);
    let mut paths = folder.under("spec");
    paths.retain(|path| path.ends_with(".yaml"));
    paths.sort();
    for path in paths {
        let Some(content) = folder.read(&path).ok().and_then(|b| String::from_utf8(b).ok()) else { continue };
        let migration = migrate(&content);
        if migration == Migration::Current {
            continue;
        }
        if let (Migration::Moved { content }, false) = (&migration, dry_run) {
            std::fs::write(files::join(root, &path), content)?;
        }
        if !on_file(&path, &migration) {
            break;
        }
    }
    Ok(())
}
