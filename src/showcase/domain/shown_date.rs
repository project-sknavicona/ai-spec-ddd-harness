//! 画面に出す日付の書き方。

/// `2026-12-22` で始まる日付か日時を、「2026 年 12 月 22 日」にする。日付の形でなければ、そのまま返す。
pub fn japanese_date(date: &str) -> String {
    let parts: Vec<&str> = date.get(..10).unwrap_or_default().split('-').collect();
    match parts[..] {
        [year, month, day] => format!("{year} 年 {} 月 {} 日", month.trim_start_matches('0'), day.trim_start_matches('0')),
        _ => date.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_leading_zeros_and_time() {
        assert_eq!(japanese_date("2026-01-02T03:04:05Z"), "2026 年 1 月 2 日");
        assert_eq!(japanese_date("きのう"), "きのう");
    }
}
