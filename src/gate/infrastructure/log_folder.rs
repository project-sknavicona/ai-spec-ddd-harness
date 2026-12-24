//! フックの記録のフォルダー（`.sdh/log/`）。どの記録も、書けなくてもフックの判定は変えない。

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::foundation::domain::json::compact_escaped;
use crate::foundation::infrastructure::{clock, files};
use crate::json_map;

const LOG_DIR: &str = ".sdh/log";
/// 拒否の記録。
const REFUSALS_FILE: &str = "hook.ndjson";
/// Bash の実行の前に残す印。
const BASH_START_FILE: &str = "bash-start";
/// セッションごとの、渡した約束の記録。
const HANDED_DIR: &str = "contract";

/// 案件の `.sdh/log/`。
pub struct LogFolder {
    folder: PathBuf,
}

impl LogFolder {
    pub fn new(root: &Path) -> LogFolder {
        LogFolder { folder: files::join(root, LOG_DIR) }
    }

    /// フォルダーを作れたか。中のファイルをすべて git の管理から外す .gitignore も置く。
    /// 案件の .gitignore に書き忘れると、記録がコミットに入り、受領証を前のコミットから引き継げなくなるため。
    fn prepare(&self) -> bool {
        let created = std::fs::create_dir_all(&self.folder).is_ok();
        if created {
            let _ = files::write_if_missing(&self.folder.join(".gitignore"), "# sdh のフックの記録。リポジトリには含めない\n*\n");
        }
        created
    }

    /// 拒否した操作を 1 行の JSON で書き足す。
    pub fn append_refusal(&self, event: &str, tool: &str, reason: &str) {
        if self.prepare() {
            let entry = json_map! {"at" => clock::now_rfc3339(), "event" => event, "tool" => tool, "reason" => reason};
            append(&self.folder.join(REFUSALS_FILE), &compact_escaped(&entry));
        }
    }

    /// Bash の実行の前の印を書き直す。中身は、フォルダーを作れたときだけ求める。
    pub fn write_bash_start(&self, content: &dyn Fn() -> String) {
        if self.prepare() {
            let _ = std::fs::write(self.folder.join(BASH_START_FILE), content());
        }
    }

    pub fn read_bash_start(&self) -> Option<String> {
        std::fs::read_to_string(self.folder.join(BASH_START_FILE)).ok()
    }

    /// 渡した約束の記録 name に、line がまだ無いか。無ければ書き足す。記録できなければ、毎回真を返す。
    pub fn is_first_handover(&self, name: &str, line: &str) -> bool {
        let folder = self.folder.join(HANDED_DIR);
        if !self.prepare() || std::fs::create_dir_all(&folder).is_err() {
            return true;
        }
        let file = folder.join(name);
        let is_first = !std::fs::read_to_string(&file).unwrap_or_default().lines().any(|handed| handed == line);
        if is_first {
            append(&file, line);
        }
        is_first
    }
}

fn append(file: &Path, line: &str) {
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(file) {
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}
