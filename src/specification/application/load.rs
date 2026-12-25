//! 案件のフォルダーから仕様を読む。

use std::fmt;
use std::path::{Path, PathBuf};

use crate::specification::domain::position::Problem;
use crate::specification::domain::reference_check::check_references;
use crate::specification::domain::spec::Spec;
use crate::specification::infrastructure::project_folder::ProjectFolder;

/// spec/ が無いので、仕様を読めない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSpec;

impl fmt::Display for NoSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("spec/ がありません")
    }
}

impl std::error::Error for NoSpec {}

/// 読み込んだ仕様。
#[derive(Debug, Clone)]
pub struct LoadedSpec {
    /// 案件のルート
    pub root: PathBuf,
    pub spec: Spec,
    /// 読み込みと形の誤り（読んだ順）。語彙・ID・参照の誤りは含まない
    pub form_problems: Vec<Problem>,
}

impl LoadedSpec {
    /// 形の誤りの後に、語彙・ID・参照の誤りを並べたもの。tool_version は、実行している sdh のバージョン。
    pub fn all_problems(&self, tool_version: &str) -> Vec<Problem> {
        let mut problems = self.form_problems.clone();
        problems.extend(check_references(&self.spec, tool_version));
        problems
    }

    /// 案件のファイルを読む手段。
    pub fn files(&self) -> ProjectFolder {
        ProjectFolder::new(&self.root)
    }
}

/// 案件のルート root の spec/ を読む。形の誤りがあっても、読めた分を返す。
pub fn load(root: &Path) -> Result<LoadedSpec, NoSpec> {
    if !root.join("spec").is_dir() {
        return Err(NoSpec);
    }
    let (spec, form_problems) = Spec::read(&ProjectFolder::new(root));
    Ok(LoadedSpec { root: root.to_path_buf(), spec, form_problems })
}
