//! 日付と日時の形。現在の時刻は `infrastructure::clock` で読む。

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, FixedOffset, NaiveDate};

/// 暦にある日付を、桁をそろえた `YYYY-MM-DD` で書いたものか。この形なら、文字列の比較が日付の前後と一致する。
pub fn is_date(s: &str) -> bool {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok_and(|d| d.format("%Y-%m-%d").to_string() == s)
}

/// 日時（RFC 3339。`2026-11-22T15:51:48Z` の形）を読む。
pub fn parse_rfc3339(s: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(s).ok()
}

/// 秒より細かい部分を切り捨てる。ファイルの時刻が秒の単位の環境で、時刻を比較するときに使う。
pub fn floor_to_second(t: SystemTime) -> SystemTime {
    t.duration_since(UNIX_EPOCH).map_or(t, |d| UNIX_EPOCH + Duration::from_secs(d.as_secs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_existing_dates_with_padding() {
        assert!(is_date("2026-06-30") && is_date("2028-02-29"));
        for bad in ["", "2026-6-30", "2026-02-30", "2026-13-01", "2026/06/30", "2026-06-30T00:00:00Z", " 2026-06-30"] {
            assert!(!is_date(bad), "{bad}");
        }
    }

    #[test]
    fn floors_and_parses() {
        let t = UNIX_EPOCH + Duration::from_millis(12_345);
        assert_eq!(floor_to_second(t), UNIX_EPOCH + Duration::from_secs(12));
        assert_eq!(parse_rfc3339("1970-01-01T09:00:01+09:00").unwrap().timestamp(), 1);
        assert!(parse_rfc3339("2026-11-22").is_none());
    }
}
