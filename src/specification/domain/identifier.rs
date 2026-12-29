//! ID の形。種類と番号から成る「番号の部分」と、何のための要素かを表す「キーワード」に分ける。
//! 番号の部分を取り出す処理は、ここにだけ置く。

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

/// ID の後ろに付けるキーワードの正規表現（例：`DOOD`、`SELF-UPDATE`）。
pub const KEYWORD_PATTERN: &str = r"[A-Z][A-Z0-9]*(?:-[A-Z][A-Z0-9]*)*";

static TOP_ID: LazyLock<Regex> = LazyLock::new(|| pattern(r"^([A-Z][A-Z0-9]*)-([0-9]{4,})"));
static CHILD_ID: LazyLock<Regex> = LazyLock::new(|| pattern(r"^([A-Z][A-Z0-9]*)-([0-9]{4,})-([0-9]{2,})"));

fn pattern(head: &str) -> Regex {
    Regex::new(&format!("{head}(?:-({KEYWORD_PATTERN}))?$")).expect("ID の正規表現は正しい")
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
    let m = TOP_ID.captures(id)?;
    Some((m.get(1)?.as_str(), m.get(2)?.as_str()))
}

/// 要素の ID のうち、キーワードの無い、番号だけの形か（`STORY-0001`）。
pub fn is_number_only(id: &str) -> bool {
    split_top(id).is_some() && keyword(id).is_empty()
}

/// 要求と受入基準の ID（`REQ-0012-01` など）の種類と、機能仕様の番号。形が違えば None。
pub fn split_child(id: &str) -> Option<(&str, &str)> {
    let m = CHILD_ID.captures(id)?;
    Some((m.get(1)?.as_str(), m.get(2)?.as_str()))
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
            ("FEAT", "FEAT", ""),
            ("", "", ""),
            ("X-1-", "X-1-", ""),
        ] {
            assert_eq!((number_part(id), keyword(id)), (number, word), "{id}");
        }
    }

    #[test]
    fn tells_an_id_without_a_keyword() {
        for (id, want) in [("STORY-0001", true), ("STORY-0001-LIST", false), ("STORY-001", false), ("STORY", false), ("", false)] {
            assert_eq!(is_number_only(id), want, "{id}");
        }
    }

    #[test]
    fn splits_kind_and_number() {
        assert_eq!(split_top("INV-0001-KEEP"), Some(("INV", "0001")));
        assert_eq!(split_top("INV-001"), None);
        assert_eq!(split_child("REQ-0012-01"), Some(("REQ", "0012")));
        assert_eq!(split_child("REQ-0012"), None);
    }
}
