//! 年ごとの集計の規則：年は 1000〜9999 の 4 桁の整数で、問い合わせに 1 つだけ。

/// `year` の値の並び（問い合わせにある `year` を、あるだけ）から年を決める。
pub fn parse_year(values: &[&str]) -> Result<i32, String> {
    let message = "年は、1000〜9999 の 4 桁の整数で、1 つだけ入力してください".to_string();
    let [value] = values else {
        return Err(message);
    };
    if value.len() != 4 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(message);
    }
    match value.parse::<i32>() {
        Ok(year) if (1000..=9999).contains(&year) => Ok(year),
        _ => Err(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_digit_years_from_1000_are_accepted() {
        assert_eq!(parse_year(&["2026"]).unwrap(), 2026);
        assert_eq!(parse_year(&["1000"]).unwrap(), 1000);
        assert_eq!(parse_year(&["9999"]).unwrap(), 9999);
    }

    #[test]
    fn other_years_and_repeated_or_missing_years_are_rejected() {
        for v in ["abc", "20", "999", "0999", "10000", "2026.5", "-2026", "", "２０２６", "+202"] {
            assert!(parse_year(&[v]).is_err(), "{v}");
        }
        assert!(parse_year(&[]).is_err());
        assert!(parse_year(&["2026", "2025"]).is_err());
    }
}
