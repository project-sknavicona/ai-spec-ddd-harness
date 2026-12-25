//! 方針 OncePerSession（POL-0701-ONCE-PER-SESSION）：約束を渡す回数と長さ。

use crate::foundation::domain::digest::sha256_labeled;

/// 約束の渡し方。
pub struct OncePerSession {
    /// 本文の文字数の上限。Claude Code が受け取れる 10,000 文字より小さくする
    pub max_chars: usize,
}

impl Default for OncePerSession {
    fn default() -> OncePerSession {
        OncePerSession { max_chars: 6000 }
    }
}

impl OncePerSession {
    /// 上限を超える約束を、上限までにある最後の改行で切り、全体を見る方法を書いた行を付ける。
    pub fn excerpt(&self, contract: &str, path: &str) -> String {
        let Some((end, _)) = contract.char_indices().nth(self.max_chars) else { return contract.to_string() };
        let head = &contract[..end];
        let head = head.rfind('\n').map_or(head, |newline| &head[..=newline]);
        format!("{head}…（長いので途中まで。全体は sdh contract {path}）\n")
    }

    /// セッションごとの、渡した約束の記録のファイル名。ID が無ければ None（毎回渡す）。
    pub fn record_name(session: &str) -> Option<String> {
        let safe = |c: char| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' };
        (!session.is_empty()).then(|| session.chars().map(safe).collect())
    }

    /// 渡したことを表す行。渡す文が変われば、違う行になる。
    pub fn record_line(path: &str, handed: &str) -> String {
        format!("{path}\t{}", sha256_labeled(handed.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_without_newline_keeps_the_limit() {
        let policy = OncePerSession { max_chars: 3 };
        assert_eq!(policy.excerpt("あいう", "f"), "あいう");
        assert_eq!(policy.excerpt("あいうえ", "f"), "あいう…（長いので途中まで。全体は sdh contract f）\n");
    }

    #[test]
    fn record_name_has_no_path() {
        assert_eq!(OncePerSession::record_name("../a b").as_deref(), Some("___a_b"));
        assert_eq!(OncePerSession::record_name(""), None);
    }
}
