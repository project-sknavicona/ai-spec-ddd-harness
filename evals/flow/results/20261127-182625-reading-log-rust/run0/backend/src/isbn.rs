//! ISBN の検査と、13 桁へのそろえ（用語集「ISBN」）。

/// ISBN の文字列（ハイフン・空白は除く）を検査し、13 桁にそろえて返す。
/// 10 桁は先頭に 978 を付け、検査用の数字を計算し直す。13 桁は 978 か 979 で始まるものだけ。
pub fn normalize(input: &str) -> Result<String, String> {
    let s: String = input.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect();
    match s.len() {
        10 => {
            if !valid_isbn10(&s) {
                return Err("ISBN の検査用の数字が合いません".into());
            }
            Ok(with_check13(&format!("978{}", &s[..9])))
        }
        13 => {
            if !(s.starts_with("978") || s.starts_with("979")) || !s.bytes().all(|b| b.is_ascii_digit()) {
                return Err("13 桁の ISBN は 978 か 979 で始まる数字でなければなりません".into());
            }
            if with_check13(&s[..12]) != s {
                return Err("ISBN の検査用の数字が合いません".into());
            }
            Ok(s)
        }
        _ => Err("ISBN は 10 桁か 13 桁でなければなりません".into()),
    }
}

fn valid_isbn10(s: &str) -> bool {
    let b = s.as_bytes();
    let mut sum = 0u32;
    for (i, c) in b.iter().enumerate() {
        let v = match c {
            b'0'..=b'9' => (*c - b'0') as u32,
            b'X' | b'x' if i == 9 => 10,
            _ => return false,
        };
        sum += v * (10 - i as u32);
    }
    sum % 11 == 0
}

fn with_check13(first12: &str) -> String {
    let sum: u32 = first12
        .bytes()
        .enumerate()
        .map(|(i, c)| (c - b'0') as u32 * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    format!("{}{}", first12, (10 - sum % 10) % 10)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn ten_to_thirteen() {
        assert_eq!(normalize("0-306-40615-2").unwrap(), "9780306406157");
        assert_eq!(normalize("080442957X").unwrap(), "9780804429573");
    }

    #[test]
    fn rejects_bad() {
        assert!(normalize("9780306406158").is_err());
        assert!(normalize("12345").is_err());
        assert!(normalize("9770306406157").is_err());
    }
}
