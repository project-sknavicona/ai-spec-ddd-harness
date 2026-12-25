//! 案件の場所と、Go のモジュールの名前。

use std::path::Path;

use crate::attestation::domain::project_paths::{ProjectPaths, go_module};

/// カバレッジと静的解析のパスを直すのに使う値を調べる。
pub fn project_paths(root: &Path) -> ProjectPaths {
    let absolute = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    ProjectPaths {
        roots: [root, &absolute].map(|path| path.to_string_lossy().into_owned()).to_vec(),
        go_module: std::fs::read_to_string(root.join("go.mod")).map(|text| go_module(&text)).unwrap_or_default(),
    }
}
