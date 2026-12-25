//! 新しい ID の番号（INV-0204-NEXT-NUMBER）。

use regex::Regex;

use super::identifier::{KEYWORD_PATTERN, split_top};
use super::position::Positions;
use crate::foundation::domain::path::base;

/// 番号の桁数。足りなければ 0 で埋める。
const DIGITS: usize = 4;

/// 種類 kind（`FEAT` など）の、次の番号の ID（`FEAT-0007` の形）。
/// 今ある番号の最大の次にし、間の空いた番号は使わない。paths は、同じ種類の番号で始まる名前のファイル。
/// YAML として読めない書きかけのファイルや、先頭に YAML の無い ADR も数えるために、ファイル名の番号も見る。
pub fn next_id(kind: &str, positions: &Positions, paths: &[String]) -> String {
    let in_ids = positions.ids().filter_map(|(id, _)| split_top(id)).filter(|(k, _)| *k == kind).map(|(_, number)| number.to_string());
    let in_names = paths.iter().filter_map(|path| leading_digits(base(path).strip_prefix(kind)?.strip_prefix('-')?));
    let last = in_ids.chain(in_names).filter_map(|number| number.parse::<u64>().ok()).max().unwrap_or(0);
    format!("{kind}-{:0DIGITS$}", last + 1)
}

/// 先頭に続く数字。4 桁に満たなければ、番号ではないとみなす。
fn leading_digits(s: &str) -> Option<String> {
    let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
    (digits.len() >= DIGITS).then_some(digits)
}

/// ID の後ろに付けるキーワードとして使えるか。
pub fn is_keyword(word: &str) -> bool {
    Regex::new(&format!("^(?:{KEYWORD_PATTERN})$")).is_ok_and(|re| re.is_match(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::domain::position::Position;

    #[test]
    fn next_is_after_the_largest() {
        let mut positions = Positions::default();
        for id in ["FEAT-0002-DOOD", "FEAT-0005", "REQ-0009-01", "FLOW-0100"] {
            positions.add_id(id, Position::default());
        }
        assert_eq!(next_id("FEAT", &positions, &[]), "FEAT-0006");
        let paths = ["spec/features/FEAT-0011-X.yaml".to_string(), "spec/features/FEAT-012.yaml".to_string()];
        assert_eq!(next_id("FEAT", &positions, &paths), "FEAT-0012");
        assert_eq!(next_id("CHG", &positions, &[]), "CHG-0001");
    }

    #[test]
    fn keywords() {
        assert!(is_keyword("SELF-UPDATE"));
        for bad in ["", "dood", "A-", "1A", "A_B"] {
            assert!(!is_keyword(bad), "{bad}");
        }
    }
}
