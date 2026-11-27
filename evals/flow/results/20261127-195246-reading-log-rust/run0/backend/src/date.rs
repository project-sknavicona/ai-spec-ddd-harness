//! 日付（値オブジェクト）：「YYYY-MM-DD」で、暦に実在する日だけ。

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Date(String);

fn is_leap(y: u32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: u32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        _ => 28,
    }
}

impl Date {
    /// 実在する日だけを受け付ける。`label` は誤りの文に使う項目名（例：「買った日」）。
    pub fn parse(input: &str, label: &str) -> Result<Date, String> {
        let message = format!("{label}は、実在する日付を「2026-03-05」の形で入力してください");
        let bytes = input.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(message);
        }
        let digits = |range: std::ops::Range<usize>| -> Option<u32> {
            let part = &input[range];
            if part.bytes().all(|b| b.is_ascii_digit()) {
                part.parse().ok()
            } else {
                None
            }
        };
        let (Some(y), Some(m), Some(d)) = (digits(0..4), digits(5..7), digits(8..10)) else {
            return Err(message);
        };
        if y == 0 || !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return Err(message);
        }
        Ok(Date(input.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_dates_are_accepted() {
        for d in ["2026-03-05", "2024-02-29", "2099-01-01", "0001-01-01"] {
            assert!(Date::parse(d, "日").is_ok(), "{d}");
        }
    }

    #[test]
    fn unreal_or_badly_written_dates_are_rejected() {
        for d in ["2026-02-30", "2025-02-29", "2026-13-01", "2026-00-10", "2026/03/05", "2026-3-5", "abc", "", "0000-01-01", "２０２６-03-05", "2026-03-05 "] {
            assert!(Date::parse(d, "日").is_err(), "{d}");
        }
    }

    #[test]
    fn dates_compare_in_calendar_order() {
        let a = Date::parse("2026-03-05", "日").unwrap();
        let b = Date::parse("2026-12-01", "日").unwrap();
        assert!(a < b);
    }
}
