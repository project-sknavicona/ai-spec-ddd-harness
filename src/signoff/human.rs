//! 人の端末から動いているかの確かめ（04 の「誰が審査・承認できるか」の 1）。

/// 人の端末からでないとき。
pub const ERR_NOT_HUMAN: &str = "審査・承認・受容は、人の端末からしかできません（標準入力が端末でない、または Claude Code の中で動いている）";

/// Claude Code が子プロセスに渡す環境変数。どれかがあれば、AI のセッションの中で動いているとみなす。
const CLAUDE_ENV: &[&str] = &["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"];

/// 人の端末から動いているかを確かめる。誤りは ERR_NOT_HUMAN。
/// 善意の AI のうっかりを止めるためのもので、回避はできる。最後の検査は CI。
pub fn check_human() -> Result<(), String> {
    for k in CLAUDE_ENV {
        if std::env::var_os(k).is_some_and(|v| !v.is_empty()) {
            return Err(ERR_NOT_HUMAN.into());
        }
    }
    if !stdin_is_char_device() {
        return Err(ERR_NOT_HUMAN.into());
    }
    Ok(())
}

/// 標準入力が文字デバイスか（Go の os.ModeCharDevice と同じ見方）。
#[cfg(unix)]
fn stdin_is_char_device() -> bool {
    use std::os::fd::AsFd;
    use std::os::unix::fs::FileTypeExt;
    let Ok(fd) = std::io::stdin().as_fd().try_clone_to_owned() else { return false };
    std::fs::File::from(fd).metadata().is_ok_and(|m| m.file_type().is_char_device())
}

#[cfg(not(unix))]
fn stdin_is_char_device() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}
