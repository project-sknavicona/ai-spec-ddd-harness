//! プラグインのフォルダーを読む処理。

use std::path::Path;

use crate::foundation::domain::path::match_path;
use crate::foundation::infrastructure::{files, git};
use crate::procedure::domain::document::ProcedureDocument;
use crate::procedure::domain::plugin_contents::PluginContents;

/// 検査する文書のパス。
const DOCUMENTS: [&str; 4] = ["README.md", "docs/**/*.md", "skills/*/SKILL.md", "agents/*.md"];

/// プラグインのフォルダーから読んだもの。
#[derive(Debug, Clone)]
pub struct PluginFolder {
    pub documents: Vec<ProcedureDocument>,
    pub contents: PluginContents,
}

/// 文書と、実際にあるものの一覧を読む。UTF-8 で読めない文書があれば Err。
pub fn read(root: &Path) -> Result<PluginFolder, String> {
    let files = distributed_files(root);
    let mut documents = vec![];
    for path in files.iter().filter(|f| DOCUMENTS.iter().any(|d| match_path(d, f))) {
        let text = std::fs::read_to_string(files::join(root, path)).map_err(|e| format!("{path}: {e}"))?;
        documents.push(ProcedureDocument::parse(path, &text));
    }
    let contents = PluginContents::new(files, &documents);
    Ok(PluginFolder { documents, contents })
}

/// 配布するファイル。git が無視するもの（ビルドの結果など）は除く。git のリポジトリでなければ、すべてのファイル。
fn distributed_files(root: &Path) -> Vec<String> {
    let mut out = match git::run(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]) {
        Ok(list) => list.split('\0').filter(|f| !f.is_empty() && files::join(root, f).is_file()).map(Into::into).collect(),
        Err(_) => files::walk(root, &|dir| dir == ".git"),
    };
    out.sort();
    out.dedup();
    out
}
