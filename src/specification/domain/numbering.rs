//! 新しい ID の番号（INV-0204-NEXT-NUMBER）。

use std::collections::BTreeSet;

use chrono::{DateTime, FixedOffset, SecondsFormat, Utc};
use regex::Regex;

use super::identifier::{KEYWORD_PATTERN, TIME_NUMBER_CHARS, TIME_NUMBER_LENGTH, is_time_number, split_top};
use super::position::Positions;
use crate::foundation::domain::path::base;

/// 番号の起点（2026-01-01T00:00:00Z）の、1970 年からのミリ秒。
const START: i64 = 1_767_225_600_000;
/// 番号で表せる最後の値（`9ZZZZZZZ`）。先頭を数字に限るので、10 × 32 の 7 乗より 1 小さい。
const LAST: i64 = 10 * (1 << 35) - 1;

/// ファイルの中に手で書く要素の、ID の種類。`sdh new id` が ID だけを出す。
pub const HANDWRITTEN_KINDS: [&str; 10] = ["PRN", "INV", "POL", "LAW", "REL", "TR", "E2E", "ENV", "QLT", "OPS"];

/// 種類 kind（`FEAT` など）の、新しい ID（`FEAT-0X54G1A8` の形）。番号は時刻 now から求める。
/// 同じ種類の番号と重なる値と、番号に使えない値は避け、次のミリ秒の値にする。paths は、同じ種類の番号で始まる名前のファイル。
/// YAML として読めない書きかけのファイルや、先頭に YAML の無い ADR も避けるために、ファイル名の番号も見る。
pub fn new_id(kind: &str, now: DateTime<FixedOffset>, positions: &Positions, paths: &[String]) -> Result<String, String> {
    let in_ids = positions.ids().filter_map(|(id, _)| split_top(id)).filter(|(k, _)| *k == kind).map(|(_, number)| number);
    let in_names = paths.iter().filter_map(|path| base(path).strip_prefix(kind)?.strip_prefix('-')).map(first_word);
    let used: BTreeSet<&str> = in_ids.chain(in_names).collect();
    let start = now.timestamp_millis() - START;
    let values = if start < 0 { start..start } else { start..LAST + 1 };
    let number = values.map(time_number).find(|number| is_time_number(number) && !used.contains(number.as_str()));
    number.map(|number| format!("{kind}-{number}")).ok_or_else(|| {
        let shown = |t: DateTime<Utc>| t.to_rfc3339_opts(SecondsFormat::Millis, true);
        let at = |value: i64| DateTime::from_timestamp_millis(START + value).map(shown).unwrap_or_default();
        format!(
            "端末の時刻（{}）からは、新しい番号を付けられません（使えるのは {} から {} まで。時計が正しければ、sdh を新しくしてください）",
            shown(now.to_utc()),
            at(0),
            at(LAST)
        )
    })
}

/// 起点からのミリ秒を、32 進の 8 文字で表したもの。
fn time_number(value: i64) -> String {
    let digits = (0..TIME_NUMBER_LENGTH).rev().map(|place| (value >> (5 * place)) & 31);
    digits.map(|digit| char::from(TIME_NUMBER_CHARS[digit as usize])).collect()
}

/// 先頭に続く英数字。
fn first_word(s: &str) -> &str {
    &s[..s.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(s.len())]
}

/// ID の後ろに付けるキーワードとして使えるか。
pub fn is_keyword(word: &str) -> bool {
    Regex::new(&format!("^(?:{KEYWORD_PATTERN})$")).is_ok_and(|re| re.is_match(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::domain::position::Position;

    fn at(time: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(time).unwrap()
    }

    #[test]
    fn number_from_the_time() {
        for (time, number) in [
            ("2026-01-01T00:00:00Z", "00000000"),
            ("2026-01-01T09:00:00.009+09:00", "00000009"),
            // 4 桁以上の数字の後ろが英字だけの値は使わない
            ("2026-01-01T09:00:00.010+09:00", "00000010"),
            ("2026-01-01T09:00:00.031+09:00", "00000010"),
            ("2026-12-29T09:30:05Z", "0X54G1A8"),
            ("2036-11-20T19:43:03.679Z", "9ZZZZZZZ"),
        ] {
            assert_eq!(new_id("FEAT", at(time), &Positions::default(), &[]).unwrap(), format!("FEAT-{number}"));
        }
        for time in ["2025-12-31T23:59:59.999Z", "2036-11-20T19:43:03.680Z"] {
            assert!(new_id("FEAT", at(time), &Positions::default(), &[]).unwrap_err().contains(time));
        }
    }

    #[test]
    fn avoids_used_numbers_of_the_same_kind() {
        let mut positions = Positions::default();
        for id in ["FEAT-0X54G1A8-DOOD", "REQ-0X54G1A9-01", "FLOW-0X54G1AA"] {
            positions.add_id(id, Position::default());
        }
        let time = at("2026-12-29T09:30:05Z");
        assert_eq!(new_id("FEAT", time, &positions, &[]).unwrap(), "FEAT-0X54G1A9");
        let paths = ["spec/features/FEAT-0X54G1A9-X.yaml".to_string(), "spec/features/FEAT-0X54G1AA.yaml".to_string()];
        assert_eq!(new_id("FEAT", time, &positions, &paths).unwrap(), "FEAT-0X54G1AB");
        assert_eq!(new_id("CHG", time, &positions, &paths).unwrap(), "CHG-0X54G1A8");
    }

    #[test]
    fn keywords() {
        assert!(is_keyword("SELF-UPDATE"));
        for bad in ["", "dood", "A-", "1A", "A_B"] {
            assert!(!is_keyword(bad), "{bad}");
        }
    }
}
