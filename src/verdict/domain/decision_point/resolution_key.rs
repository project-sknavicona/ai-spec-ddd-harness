//! 値オブジェクト ResolutionKey：要判断事項の鍵。

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

static WRITTEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Z]+[0-9]+):([^\s:]+)$").expect("鍵の正規表現は正しい"));

/// 要判断事項を見分ける鍵（`<規則>:<場所>`）。問いの文と件数は含めない（INV-0505-KEY）。
/// 対処の記録と資料は、この鍵が同じなら同じ項目とみなす。1 つの一覧に、同じ鍵の項目が 2 つ以上あることもある。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResolutionKey {
    rule: String,
    place: String,
}

impl ResolutionKey {
    pub(super) fn new(rule: &str, place: &str) -> ResolutionKey {
        ResolutionKey { rule: rule.to_string(), place: place.to_string() }
    }

    /// 利用者が書いた鍵。直して一覧に出なくなった項目の対処を残すときに使う。鍵の形でなければ None。
    pub fn written(text: &str) -> Option<ResolutionKey> {
        let parts = WRITTEN.captures(text)?;
        Some(ResolutionKey::new(&parts[1], &parts[2]))
    }

    /// 規則の名前（`F1` など）。
    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// 場所。資料では、項目を示す位置の名前にもなる。
    pub fn place(&self) -> &str {
        &self.place
    }
}

impl fmt::Display for ResolutionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.rule, self.place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_keys_need_a_rule_and_a_place() {
        let key = ResolutionKey::written("F6:field-out").unwrap();
        assert_eq!((key.rule(), key.place(), key.to_string().as_str()), ("F6", "field-out", "F6:field-out"));
        for wrong in ["abc", "F6", "F6:", "f6:x", "F6:a b", "F6:a:b", " F6:x"] {
            assert_eq!(ResolutionKey::written(wrong), None, "{wrong}");
        }
    }
}
