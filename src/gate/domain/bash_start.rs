//! Bash の実行の前に残す印。実行の間に書き換わったファイルと、削除された記録を見つけるのに使う。

use std::collections::BTreeSet;
use std::time::SystemTime;

use crate::foundation::domain::date::parse_rfc3339;

/// 実行の開始時刻と、その時点で無くなっていた記録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BashStart {
    pub at: SystemTime,
    /// 実行の前から無い記録のパス。人が取り消したものなので、AI の削除とみなさない
    pub deleted: BTreeSet<String>,
}

impl BashStart {
    /// 印のファイルの中身。1 行目が時刻、2 行目からが無くなっていた記録。
    pub fn text(at: &str, deleted: &[String]) -> String {
        [&[at.to_string()], deleted].concat().join("\n")
    }

    /// 印のファイルを読む。1 行目が時刻でなければ None。
    pub fn read(text: &str) -> Option<BashStart> {
        let mut lines = text.lines();
        let at = parse_rfc3339(lines.next()?.trim())?.into();
        Some(BashStart { at, deleted: lines.map(str::to_string).collect() })
    }
}
