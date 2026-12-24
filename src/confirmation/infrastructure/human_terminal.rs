//! 人の端末から実行されているかの確認（INV-0603-HUMAN-TERMINAL）。
//! AI が人の確認を代わりに記録するのを防ぐ。実際の環境を調べるのは、ここだけにする。

use std::ffi::OsString;

/// 人の端末でないときの文。
pub const NOT_HUMAN: &str = "審査・承認・受容は、人の端末からしかできません（標準入力が端末でない、または Claude Code の中で動いている）";

/// Claude Code が、実行するコマンドに渡す環境変数。どちらかがあれば、AI のセッションの中とみなす。
const CLAUDE_VARIABLES: [&str; 2] = ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"];

/// 人の端末から実行されているか。違えば、その旨の文を返す。
pub fn check_human() -> Result<(), String> {
    let values = CLAUDE_VARIABLES.map(|name| std::env::var_os(name).unwrap_or_default());
    decide(&values, stdin_is_terminal())
}

/// Claude Code が渡す環境変数の値と、標準入力が端末かから決める。値が空なら、環境変数が無いのと同じとみなす。
pub fn decide(claude_values: &[OsString], stdin_is_terminal: bool) -> Result<(), String> {
    let in_claude = claude_values.iter().any(|value| !value.is_empty());
    if in_claude || !stdin_is_terminal { Err(NOT_HUMAN.into()) } else { Ok(()) }
}

/// 標準入力が文字デバイスか。
// 0.9.19 と同じ動き：端末かどうかを、文字デバイスかだけで判断する（spec/detail/FEAT-0024-COMPAT.md の「同じ動きにしたもの」）
#[cfg(unix)]
fn stdin_is_terminal() -> bool {
    use std::os::fd::AsFd;
    use std::os::unix::fs::FileTypeExt;
    let stdin = std::io::stdin().as_fd().try_clone_to_owned().map(std::fs::File::from);
    stdin.and_then(|file| file.metadata()).is_ok_and(|m| m.file_type().is_char_device())
}

#[cfg(not(unix))]
fn stdin_is_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}
