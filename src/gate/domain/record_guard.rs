//! sdh だけが書く記録の保護（INV-0702-RECORDS）。

use crate::specification::domain::record_place::{ENVIRONMENTS_DIR, RECEIPTS_DIR, RESOLUTIONS_DIR, REVIEWS_DIR, is_write_protected};

/// 記録への書き込みなら、拒否する理由。
pub fn write_refusal(path: &str) -> Option<String> {
    is_write_protected(path).then(|| format!("{path} は sdh コマンドだけが書く記録です。AI は書き換えません"))
}

/// 記録の削除を取り消させる理由。
pub fn deletion_refusal(path: &str) -> String {
    format!("{path} は sdh コマンドだけが書く記録です。AI は消しません")
}

/// AI が実行してよい sdh のコマンド（attest・env attest・review・resolve）が書く記録か。Bash の実行の後の検査で、対象から外す。
pub fn is_written_by_ai_command(path: &str) -> bool {
    [RECEIPTS_DIR, ENVIRONMENTS_DIR, REVIEWS_DIR, RESOLUTIONS_DIR].iter().any(|dir| path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/')))
}
