//! ISBN の検査と 13 桁への統一（spec/detail/FEAT-0001.md）。

/// 13 桁（ハイフン無し）に直した ISBN。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Isbn(String);

impl Isbn {
    /// 入力を検査し、13 桁に直す。誤りは日本語の文で返す。
    pub fn parse(input: &str) -> Result<Isbn, String> {
        normalize(input).map(Isbn)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn normalize(input: &str) -> Result<String, String> {
    let cleaned: String = input
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .collect();
    let shape_err = || "ISBN は 10 桁か 13 桁の数字で入力してください".to_string();
    let sum_err = || "ISBN のチェックディジットが合いません".to_string();
    let chars: Vec<char> = cleaned.chars().collect();
    match chars.len() {
        10 => {
            let mut sum = 0u32;
            for (i, c) in chars.iter().enumerate() {
                let v = if i == 9 && (*c == 'X' || *c == 'x') {
                    10
                } else if c.is_ascii_digit() {
                    c.to_digit(10).unwrap()
                } else {
                    return Err(shape_err());
                };
                sum += v * (10 - i as u32);
            }
            if sum % 11 != 0 {
                return Err(sum_err());
            }
            let body: String = std::iter::once('9')
                .chain(std::iter::once('7'))
                .chain(std::iter::once('8'))
                .chain(chars[..9].iter().copied())
                .collect();
            Ok(format!("{}{}", body, check13(&body)))
        }
        13 => {
            if !chars.iter().all(|c| c.is_ascii_digit()) {
                return Err(shape_err());
            }
            let body: String = chars[..12].iter().collect();
            if check13(&body) != chars[12] {
                return Err(sum_err());
            }
            Ok(cleaned)
        }
        _ => Err(shape_err()),
    }
}

fn check13(d12: &str) -> char {
    let sum: u32 = d12
        .chars()
        .enumerate()
        .map(|(i, c)| c.to_digit(10).unwrap() * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    char::from_digit((10 - sum % 10) % 10, 10).unwrap()
}
