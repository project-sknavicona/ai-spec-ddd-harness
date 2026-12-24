//! GitHub Actions が渡す環境変数と、イベントのファイルの読み取り。ネットワークには接続しない。

use std::path::Path;

use crate::foundation::domain::github::{CommitRange, parse_event};

/// GitHub Actions の中で動いているか。
pub fn running_in_actions() -> bool {
    std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true")
}

/// 今のイベントで確認するコミットの範囲（環境変数 GITHUB_EVENT_PATH のファイルから読む）。
pub fn event_range() -> Result<CommitRange, String> {
    match std::env::var("GITHUB_EVENT_PATH") {
        Ok(path) if !path.is_empty() => read_event_range(Path::new(&path)),
        _ => Err("GITHUB_EVENT_PATH がありません".into()),
    }
}

/// イベントのファイルから、範囲を読む。
pub fn read_event_range(path: &Path) -> Result<CommitRange, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    parse_event(&String::from_utf8_lossy(&bytes))
}
