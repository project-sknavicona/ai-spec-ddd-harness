//! 安全に関わる語と、それを含む要求の文の抜き出し。

/// 安全に関わる語。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SecurityWord {
    pub word: &'static str,
    /// 画面に出す名前
    pub label: &'static str,
    /// 権限を広げるか、隔離を無効にする設定か。そうでない語は、書いてあるだけでは危険とは限らない
    pub widens_access: bool,
}

const fn setting(word: &'static str, label: &'static str) -> SecurityWord {
    SecurityWord { word, label, widens_access: true }
}

const fn mention(word: &'static str) -> SecurityWord {
    SecurityWord { word, label: word, widens_access: false }
}

/// 危険の大きい順。
pub(super) const SECURITY_WORDS: [SecurityWord; 11] = [
    setting("dangerously", "権限の確認を飛ばす起動（--dangerously-skip-permissions）"),
    setting("IS_SANDBOX", "root・管理者でも権限の確認を飛ばせるようにする（IS_SANDBOX）"),
    setting("NOPASSWD", "パスワード無しの sudo"),
    setting("--privileged", "特権コンテナ（--privileged）"),
    setting("label=disable", "SELinux の隔離を無効にする（label=disable）"),
    setting("docker.sock", "ホストのエンジンのソケットを渡す"),
    mention("sudo"),
    mention("パスワード"),
    mention("秘密"),
    mention("トークン"),
    mention("資格情報"),
];

/// 語を含む文がこの字数を超えたら、語の前後だけにする。
const LONGEST_SENTENCE: usize = 200;
/// 語の前後に残す字数。
const AROUND_WORD: usize = 50;

/// text のうち、最初の word を含む文。文は「。」か改行で分ける。text に word があること。
pub(super) fn sentence_with(text: &str, word: &str) -> String {
    const ENDS: [char; 2] = ['。', '\n'];
    let at = text.find(word).unwrap_or(0);
    let start = text[..at].rmatch_indices(ENDS).next().map_or(0, |(i, end)| i + end.len());
    let end = text[at..].match_indices(ENDS).next().map_or(text.len(), |(i, end)| at + i + end.len());
    let sentence = text[start..end].trim();
    if sentence.chars().count() <= LONGEST_SENTENCE {
        return with_ellipses(start > 0, sentence, end < text.len());
    }
    let chars: Vec<char> = text.chars().collect();
    let at = text[..at].chars().count();
    let (start, end) = (at.saturating_sub(AROUND_WORD), (at + word.chars().count() + AROUND_WORD).min(chars.len()));
    with_ellipses(start > 0, &chars[start..end].iter().collect::<String>(), end < chars.len())
}

fn with_ellipses(before: bool, text: &str, after: bool) -> String {
    let mark = |is_cut| if is_cut { "…" } else { "" };
    format!("{}{text}{}", mark(before), mark(after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sentence_with_the_word_is_shown() {
        assert_eq!(sentence_with("始め。sudo を使う。終わり。", "sudo"), "…sudo を使う。…");
        assert_eq!(sentence_with("sudo を使う", "sudo"), "sudo を使う");
        let long = format!("{}sudo{}", "あ".repeat(150), "い".repeat(60));
        assert_eq!(sentence_with(&long, "sudo"), format!("…{}sudo{}…", "あ".repeat(50), "い".repeat(50)));
    }
}
