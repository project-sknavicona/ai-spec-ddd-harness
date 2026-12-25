//! 方針 SamePerson（POL-0604-SAME-PERSON）：人が同じかを、git の作者のメールアドレスで決める。

/// 2 つのメールアドレスを比較する規則。大文字と小文字は区別しない。
pub struct SamePerson;

impl SamePerson {
    /// ファイルを最後に書いた人と、承認する人が同じか。書いた人が分からなければ（空）、違う人とみなす。
    pub fn wrote(author: &str, approver: &str) -> bool {
        !author.is_empty() && author.to_lowercase() == approver.to_lowercase()
    }

    /// 記録した人（か、一覧に書いた人）と同じか。
    pub fn is(recorded: &str, who: &str) -> bool {
        recorded.eq_ignore_ascii_case(who)
    }
}
