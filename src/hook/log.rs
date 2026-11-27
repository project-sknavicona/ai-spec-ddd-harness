//! フックが止めた操作の記録。

use std::io::Write;
use std::path::Path;

use crate::gojson::{self, Value};
use crate::util::{join, now_rfc3339};

/// フックが止めた操作の記録の置き場所（根からの相対パス）。
/// AI が禁じられた操作をしようとした回数を数えるのに使う（性能の測定など）。リポジトリには含めない。
pub const LOG_PATH: &str = ".sdh/log/hook.ndjson";

/// フックの記録の置き場所（根からの相対パス）。
pub const LOG_DIR: &str = ".sdh/log";

/// 記録の置き場所を作る。置き場所そのものに、中身をすべて git から外す .gitignore を置く。
/// 案件の .gitignore に頼ると、書き忘れたときに記録がコミットに混ざり、
/// 承認の前のコミットが記録だけのものになって、受領証をさかのぼれなくなるため。
pub fn ensure_dir(root: &Path) -> bool {
    let d = join(root, LOG_DIR);
    if std::fs::create_dir_all(&d).is_err() {
        return false;
    }
    let ig = d.join(".gitignore");
    if !ig.exists() {
        let _ = std::fs::write(&ig, "# sdh のフックの記録。リポジトリには含めない\n*\n");
    }
    true
}

/// フックが止めた操作を 1 行の JSON で書き足す。書けなくても、フックの判定は変えない。
pub fn log(root: &Path, event: &str, tool: &str, reason: &str) {
    let p = join(root, LOG_PATH);
    if !ensure_dir(root) {
        return;
    }
    let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(&p) else { return };
    let v = Value::map([
        ("at".to_string(), Value::str(now_rfc3339())),
        ("event".to_string(), Value::str(event)),
        ("tool".to_string(), Value::str(tool)),
        ("reason".to_string(), Value::str(reason)),
    ]);
    let mut line = gojson::marshal(&v);
    line.push('\n');
    let _ = f.write_all(line.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    // 記録の置き場所は、自分を git から外す .gitignore を持つ（案件の .gitignore に頼らない）。
    #[test]
    fn log_dir_ignores_itself() {
        let dir = crate::check::TempDir::new("sdh-log-").unwrap();
        log(dir.path(), "PreToolUse", "Bash", "test");
        let ig = std::fs::read_to_string(dir.path().join(".sdh/log/.gitignore")).unwrap();
        assert!(ig.lines().any(|l| l == "*"));
        assert!(dir.path().join(LOG_PATH).exists());
    }
}
