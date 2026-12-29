//! ID の形。種類と番号から成る「番号の部分」と、何のための要素かを表す「キーワード」に分ける。
//! 番号の形（POL-0208-NUMBER-FORM）と、番号の部分を取り出す処理は、ここにだけ置く。

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

/// ID の後ろに付けるキーワードの正規表現（例：`DOOD`、`SELF-UPDATE`）。
pub const KEYWORD_PATTERN: &str = r"[A-Z][A-Z0-9]*(?:-[A-Z][A-Z0-9]*)*";

/// 番号の正規表現：作った日時を表す 8 文字か、4 桁以上の数字。番号に使わない形も当てはまるので、[`is_number`] でも調べる。
pub const NUMBER_PATTERN: &str = "(?:[0-9][0-9A-HJKMNP-TV-Z]{7}|[0-9]{4,})";

/// 文章の中の ID を探すときの、番号の正規表現。形の誤り（桁の不足など）は調べない。
pub const WRITTEN_NUMBER_PATTERN: &str = r"(?:[0-9][0-9A-HJKMNP-TV-Z]{7}(?-u:\b)|[0-9]+)";

/// 作った日時を表す番号の文字数。
pub const TIME_NUMBER_LENGTH: usize = 8;

/// 作った日時を表す番号に使う文字。小さい順で、文字コードの順と同じ。数字と読み違えやすい I・L・O・U は使わない。
pub const TIME_NUMBER_CHARS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

static TOP_ID: LazyLock<Regex> = LazyLock::new(|| pattern(&format!("^([A-Z][A-Z0-9]*)-({NUMBER_PATTERN})")));
static CHILD_ID: LazyLock<Regex> = LazyLock::new(|| pattern(&format!("^([A-Z][A-Z0-9]*)-({NUMBER_PATTERN})-([0-9]{{2,}})")));

fn pattern(head: &str) -> Regex {
    Regex::new(&format!("{head}(?:-({KEYWORD_PATTERN}))?$")).expect("ID の正規表現は正しい")
}

/// 作った日時を表す 8 文字の番号か。数字だけの 8 文字も含む。
/// 4 桁以上の数字の後ろが英字だけのもの（`0001READ`）は、テストの名前の `ENV_0001Read` と見分けられないので使わない。
pub fn is_time_number(s: &str) -> bool {
    let has_form = s.len() == TIME_NUMBER_LENGTH && s.starts_with(|c: char| c.is_ascii_digit()) && s.bytes().all(|c| TIME_NUMBER_CHARS.contains(&c));
    let after_digits = s.trim_start_matches(|c: char| c.is_ascii_digit());
    let is_digits_and_word = s.len() - after_digits.len() >= 4 && !after_digits.is_empty() && after_digits.bytes().all(|c| c.is_ascii_uppercase());
    has_form && !is_digits_and_word
}

/// 番号として使える形か：作った日時を表す 8 文字か、4 桁以上の数字。
pub fn is_number(s: &str) -> bool {
    is_time_number(s) || (s.len() >= 4 && s.bytes().all(|c| c.is_ascii_digit()))
}

/// ID の番号の部分（`FEAT-0009-DOOD` → `FEAT-0009`、`AC-0009-01-SOCKET` → `AC-0009-01`）。
pub fn number_part(id: &str) -> &str {
    let keyword = id.match_indices('-').map(|(i, _)| i).find(|i| id[i + 1..].starts_with(|c: char| c.is_ascii_alphabetic()));
    &id[..keyword.unwrap_or(id.len())]
}

/// ID のキーワード（無ければ空）。
pub fn keyword(id: &str) -> &str {
    id.get(number_part(id).len() + 1..).unwrap_or("")
}

/// 要素の ID（`INV-0001` など）の種類と番号。形が違えば None。
pub fn split_top(id: &str) -> Option<(&str, &str)> {
    split(&TOP_ID, id)
}

/// 要素の ID のうち、キーワードの無い、番号だけの形か（`STORY-0001`）。
pub fn is_number_only(id: &str) -> bool {
    split_top(id).is_some() && keyword(id).is_empty()
}

/// 要求と受入基準の ID（`REQ-0012-01` など）の種類と、機能仕様の番号。形が違えば None。
pub fn split_child(id: &str) -> Option<(&str, &str)> {
    split(&CHILD_ID, id)
}

fn split<'a>(pattern: &Regex, id: &'a str) -> Option<(&'a str, &'a str)> {
    let m = pattern.captures(id)?;
    let (kind, number) = (m.get(1)?.as_str(), m.get(2)?.as_str());
    is_number(number).then_some((kind, number))
}

/// 受入基準の ID。テストは番号の部分だけで指し、受領証と承認は全体で照合する。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcceptanceId(String);

impl AcceptanceId {
    /// 書いてある文字列を、そのまま受入基準の ID とみなす。形は仕様の検査が調べる。
    pub fn new(id: &str) -> AcceptanceId {
        AcceptanceId(id.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 番号の部分（`AC-0009-01-SOCKET` → `AC-0009-01`）。
    pub fn number(&self) -> &str {
        number_part(&self.0)
    }

    pub fn keyword(&self) -> &str {
        keyword(&self.0)
    }

    /// 同じ受入基準を指すか。番号の部分だけを比べる。
    pub fn same_number(&self, other: &AcceptanceId) -> bool {
        self.number() == other.number()
    }
}

impl fmt::Display for AcceptanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_number_and_keyword() {
        for (id, number, word) in [
            ("FEAT-0009-DOOD", "FEAT-0009", "DOOD"),
            ("REQ-0009-01-SOCKET-GID", "REQ-0009-01", "SOCKET-GID"),
            ("ADR-0001", "ADR-0001", ""),
            ("FEAT-0X54G1A8-COUPON", "FEAT-0X54G1A8", "COUPON"),
            ("REQ-0X54G1A8-01-USE", "REQ-0X54G1A8-01", "USE"),
            ("FEAT", "FEAT", ""),
            ("", "", ""),
            ("X-1-", "X-1-", ""),
        ] {
            assert_eq!((number_part(id), keyword(id)), (number, word), "{id}");
        }
    }

    #[test]
    fn tells_an_id_without_a_keyword() {
        for (id, want) in [("STORY-0001", true), ("STORY-0X54G1A8", true), ("STORY-0X54G1A8-LIST", false), ("STORY-0001-LIST", false), ("STORY-001", false), ("STORY", false), ("", false)] {
            assert_eq!(is_number_only(id), want, "{id}");
        }
    }

    #[test]
    fn splits_kind_and_number() {
        assert_eq!(split_top("INV-0001-KEEP"), Some(("INV", "0001")));
        assert_eq!(split_top("INV-001"), None);
        assert_eq!(split_child("REQ-0012-01"), Some(("REQ", "0012")));
        assert_eq!(split_child("REQ-0012"), None);
        assert_eq!(split_top("INV-0X54G1A8-KEEP"), Some(("INV", "0X54G1A8")));
        assert_eq!(split_child("REQ-0X54G1A8-01"), Some(("REQ", "0X54G1A8")));
        assert_eq!(split_child("REQ-0001READ-01"), None);
    }

    #[test]
    fn forms_of_a_number() {
        for number in ["0001", "12345", "12345678", "123456789", "0X54G1A8", "1234AB5C", "123ABCDE", "00000000", "9ZZZZZZZ"] {
            assert!(is_number(number), "{number}");
        }
        for other in ["", "001", "0X54G1A", "0X54G1A8B", "0x54g1a8", "0X54G1AI", "AX54G1A8", "0001READ", "12345ABC", "1234567A"] {
            assert!(!is_number(other), "{other}");
        }
    }
}
