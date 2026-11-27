//! 日付（値オブジェクト）：時刻と時間帯を持たない西暦の暦日 "YYYY-MM-DD"。

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    year: u32,
    month: u32,
    day: u32,
}

fn is_leap(y: u32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: u32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

impl CalendarDate {
    /// "YYYY-MM-DD"（4 桁の年・2 桁の月日）だけを受け付ける。
    pub fn parse(s: &str) -> Option<CalendarDate> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let digits = |r: std::ops::Range<usize>| -> Option<u32> {
            let t = &s[r];
            if t.bytes().all(|c| c.is_ascii_digit()) {
                t.parse().ok()
            } else {
                None
            }
        };
        let (year, month, day) = (digits(0..4)?, digits(5..7)?, digits(8..10)?);
        if month == 0 || month > 12 || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(CalendarDate { year, month, day })
    }

    /// 日本時間（UTC+9）での、その時刻の暦日。
    pub fn from_unix_seconds_jst(secs: i64) -> CalendarDate {
        let days = (secs + 9 * 3600).div_euclid(86_400);
        // 1970-01-01 からの日数を、西暦の年月日にする（Howard Hinnant の方法）
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = if m <= 2 { y + 1 } else { y } as u32;
        CalendarDate { year: y, month: m, day: d }
    }

    pub fn year(&self) -> u32 {
        self.year
    }

    /// 1000-01-01 以後で、today より後ではないか（INV-0012）。
    pub fn is_recordable(&self, today: CalendarDate) -> bool {
        self.year >= 1000 && *self <= today
    }

    pub fn to_text(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac_0003_24_jst_date_rolls_over_at_utc_15() {
        // 2026-03-04 14:59:59 UTC は日本時間で 2026-03-04 23:59:59、15:00:00 UTC は 2026-03-05 00:00:00
        let utc_0304 = 1_772_582_400; // 2026-03-04 00:00:00 UTC
        assert_eq!(CalendarDate::from_unix_seconds_jst(utc_0304 + 14 * 3600 + 3599).to_text(), "2026-03-04");
        assert_eq!(CalendarDate::from_unix_seconds_jst(utc_0304 + 15 * 3600).to_text(), "2026-03-05");
        assert_eq!(CalendarDate::from_unix_seconds_jst(0).to_text(), "1970-01-01");
    }
}
