//! ISBN の決まり（INV-0001）：10 桁か 13 桁、チェックディジットを検査し、13 桁にそろえる。

/// 13 桁にそろえた ISBN（値オブジェクト）。
#[derive(Debug, Clone, PartialEq)]
pub struct Isbn(String);

impl Isbn {
    /// 入力を検査し、13 桁にそろえる。誤りは日本語の文で返す。
    pub fn parse(input: &str) -> Result<Isbn, String> {
        normalize(input).map(Isbn)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 入力された ISBN を検査し、13 桁にそろえて返す。誤りは日本語の文で返す。
pub fn normalize(input: &str) -> Result<String, String> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect();
    let chars: Vec<char> = cleaned.chars().collect();
    match chars.len() {
        10 => normalize_isbn10(&chars),
        13 => normalize_isbn13(&chars),
        _ => Err("ISBN は、ハイフンと空白を除いて 10 桁か 13 桁で入力してください".to_string()),
    }
}

fn digit(c: char) -> Option<u32> {
    if c.is_ascii_digit() {
        c.to_digit(10)
    } else {
        None
    }
}

fn isbn13_check_digit(first12: &[u32]) -> u32 {
    let sum: u32 = first12
        .iter()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { *d } else { *d * 3 })
        .sum();
    (10 - sum % 10) % 10
}

fn normalize_isbn10(chars: &[char]) -> Result<String, String> {
    let mut values = Vec::with_capacity(10);
    for (i, c) in chars.iter().enumerate() {
        let v = if i == 9 && *c == 'X' {
            10
        } else {
            digit(*c).ok_or_else(|| {
                "ISBN には、数字（10 桁の最後だけは X も可）以外を使えません".to_string()
            })?
        };
        values.push(v);
    }
    let sum: u32 = values
        .iter()
        .enumerate()
        .map(|(i, v)| v * (10 - i as u32))
        .sum();
    if sum % 11 != 0 {
        return Err("ISBN のチェックディジットが合いません".to_string());
    }
    let mut first12 = vec![9, 7, 8];
    first12.extend_from_slice(&values[..9]);
    let check = isbn13_check_digit(&first12);
    let mut out: String = first12
        .iter()
        .map(|d| char::from_digit(*d, 10).unwrap())
        .collect();
    out.push(char::from_digit(check, 10).unwrap());
    Ok(out)
}

fn normalize_isbn13(chars: &[char]) -> Result<String, String> {
    let mut values = Vec::with_capacity(13);
    for c in chars {
        values.push(digit(*c).ok_or_else(|| "ISBN には、数字以外を使えません".to_string())?);
    }
    if isbn13_check_digit(&values[..12]) != values[12] {
        return Err("ISBN のチェックディジットが合いません".to_string());
    }
    Ok(chars.iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isbn10_is_converted_to_isbn13() {
        assert_eq!(normalize("4-00-310101-4").unwrap(), "9784003101018");
        assert_eq!(normalize("4003101014").unwrap(), "9784003101018");
    }

    #[test]
    fn isbn10_with_x_is_converted() {
        let out = normalize("0-8044-2957-X").unwrap();
        assert_eq!(out, "9780804429573");
        assert!(normalize(&out).is_ok());
    }

    #[test]
    fn lowercase_x_is_rejected() {
        assert!(normalize("0-8044-2957-x").is_err());
    }

    #[test]
    fn isbn13_with_hyphens_and_spaces_is_kept() {
        assert_eq!(normalize("978-4-00-310101-8").unwrap(), "9784003101018");
        assert_eq!(normalize(" 978 4 00 310101 8 ").unwrap(), "9784003101018");
    }

    #[test]
    fn wrong_length_or_check_digit_is_rejected() {
        assert!(normalize("978400310").is_err());
        assert_eq!(
            normalize("9784003101019").unwrap_err(),
            "ISBN のチェックディジットが合いません"
        );
        assert_eq!(
            normalize("4003101015").unwrap_err(),
            "ISBN のチェックディジットが合いません"
        );
        assert!(normalize("978400310101A").is_err());
        assert!(normalize("９７８４００３１０１０１８").is_err());
    }
}
