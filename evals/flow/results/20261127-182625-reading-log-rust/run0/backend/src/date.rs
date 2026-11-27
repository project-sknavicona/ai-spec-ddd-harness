//! 日付 "YYYY-MM-DD"（実在する日付だけ）の検査。

/// 形が "YYYY-MM-DD"（ゼロ埋め）で、暦に実在する日付なら true。
pub fn is_valid(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(|c| c.is_ascii_digit());
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let y: u32 = s[0..4].parse().unwrap_or(0);
    let m: u32 = s[5..7].parse().unwrap_or(0);
    let d: u32 = s[8..10].parse().unwrap_or(0);
    if y == 0 || !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if leap { 29 } else { 28 },
    };
    d <= days
}

#[cfg(test)]
mod tests {
    use super::is_valid;

    #[test]
    fn calendar() {
        assert!(is_valid("2026-03-01"));
        assert!(is_valid("2024-02-29"));
        assert!(!is_valid("2026-02-29"));
        assert!(!is_valid("2026-02-30"));
        assert!(!is_valid("2026-3-1"));
        assert!(!is_valid("2026-13-01"));
        assert!(!is_valid("２０２６-03-01"));
    }
}
