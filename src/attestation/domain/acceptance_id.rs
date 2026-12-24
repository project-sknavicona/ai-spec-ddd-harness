//! 受入基準の ID と、テストの名前との照合。

use std::fmt;

use crate::specification::domain::identifier::number_part;

/// 仕様に書いた受入基準の ID（キーワードを含む）。受領証は、この ID ごとにテストの結果を残す。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcceptanceId(String);

impl AcceptanceId {
    pub fn new(id: &str) -> AcceptanceId {
        AcceptanceId(id.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 番号の部分。テストは、キーワードを付けずにこの部分だけを書く。
    pub fn number(&self) -> &str {
        number_part(&self.0)
    }

    /// テストの名前に、番号の部分が入っているか。区切りの記号と、大文字・小文字の違いは無視する。
    /// 続く文字が数字なら別の ID なので、含むとみなさない。
    pub fn is_in_test_name(&self, test: &str) -> bool {
        let (id, test) = (letters_and_digits(self.number()), letters_and_digits(test));
        test.match_indices(&id).any(|(at, _)| !test[at + id.len()..].starts_with(|c: char| c.is_ascii_digit()))
    }
}

/// 英字と数字だけを、小文字にして残す。
fn letters_and_digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase()
}

impl fmt::Display for AcceptanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
