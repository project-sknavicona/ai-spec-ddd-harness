//! フックが止めた操作の記録。

use std::io::Write;
use std::path::Path;

use crate::gojson::{self, Value};
use crate::util::{join, now_rfc3339};

/// フックが止めた操作の記録の置き場所（根からの相対パス）。
/// AI が禁じられた操作をしようとした回数を数えるのに使う（性能の測定など）。リポジトリには含めない。
pub const LOG_PATH: &str = ".sdh/log/hook.ndjson";

/// フックが止めた操作を 1 行の JSON で書き足す。書けなくても、フックの判定は変えない。
pub fn log(root: &Path, event: &str, tool: &str, reason: &str) {
    let p = join(root, LOG_PATH);
    if let Some(d) = p.parent()
        && std::fs::create_dir_all(d).is_err()
    {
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
