//! テストのコマンドの実行。

use std::path::Path;
use std::process::{Command, Stdio};

/// 実行した結果。
#[derive(Debug, Clone, Default)]
pub struct CommandOutput {
    /// 終了コード。シグナルで終わったときは 1
    pub exit_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// 案件のルートで実行し、終わるまで待つ。標準入力は空にする。command の先頭はプログラムの名前で、空であってはならない。
pub fn run(root: &Path, command: &[String]) -> std::io::Result<CommandOutput> {
    let output = Command::new(&command[0]).args(&command[1..]).current_dir(root).stdin(Stdio::null()).output()?;
    Ok(CommandOutput { exit_code: output.status.code().unwrap_or(1), stdout: output.stdout, stderr: output.stderr })
}
