//! ISBN の規則（INV-0002）：ハイフンを除いた 10 桁か 13 桁で検査用の数字が正しく、13 桁にそろえる。

/// 13 桁にそろえた ISBN（値オブジェクト）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Isbn(String);

impl Isbn {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum IsbnError {
    Format,
    CheckDigit,
}

impl IsbnError {
    pub fn message(&self) -> &'static str {
        match self {
            IsbnError::Format => "ISBN は 10 桁か 13 桁で入力してください",
            IsbnError::CheckDigit => "ISBN の検査用の数字が合いません",
        }
    }
}

/// 空（空白だけを含む）なら None。そうでなければ 13 桁にそろえた ISBN を返す。
pub fn normalize(raw: &str) -> Result<Option<Isbn>, IsbnError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let compact: Vec<char> = trimmed.chars().filter(|c| *c != '-').collect();
    match compact.len() {
        10 => normalize10(&compact).map(|s| Some(Isbn(s))),
        13 => normalize13(&compact).map(|s| Some(Isbn(s))),
        _ => Err(IsbnError::Format),
    }
}

fn normalize10(chars: &[char]) -> Result<String, IsbnError> {
    let mut sum = 0u32;
    for (i, c) in chars.iter().enumerate() {
        let v = match c {
            '0'..='9' => c.to_digit(10).unwrap(),
            'X' | 'x' if i == 9 => 10,
            _ => return Err(IsbnError::Format),
        };
        sum += v * (10 - i as u32);
    }
    if sum % 11 != 0 {
        return Err(IsbnError::CheckDigit);
    }
    let body: String = std::iter::once('9')
        .chain(std::iter::once('7'))
        .chain(std::iter::once('8'))
        .chain(chars[..9].iter().copied())
        .collect();
    let check = ean13_check(&body);
    Ok(format!("{body}{check}"))
}

fn normalize13(chars: &[char]) -> Result<String, IsbnError> {
    if !chars.iter().all(|c| c.is_ascii_digit()) {
        return Err(IsbnError::Format);
    }
    let all: String = chars.iter().collect();
    let expected = ean13_check(&all[..12]);
    if all.as_bytes()[12] - b'0' != expected {
        return Err(IsbnError::CheckDigit);
    }
    Ok(all)
}

/// 12 桁の数字から、13 桁目の検査用の数字を求める。
fn ean13_check(body12: &str) -> u8 {
    let sum: u32 = body12
        .bytes()
        .enumerate()
        .map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    ((10 - sum % 10) % 10) as u8
}
