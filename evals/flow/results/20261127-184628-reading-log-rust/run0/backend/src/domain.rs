//! 読書記録（reading）の値オブジェクトと集約の根。

/// 本（集約の根）。
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub isbn: Option<Isbn>,
}

/// ISBN。13 桁にそろえた文字列を持つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Isbn(String);

/// 価格。日本円の整数で 0 以上。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price(i64);

impl Price {
    pub fn new(yen: i64) -> Option<Price> {
        (yen >= 0).then_some(Price(yen))
    }

    pub fn yen(&self) -> i64 {
        self.0
    }
}

impl Isbn {
    /// 13 桁にそろえた文字列。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 記録から読み戻した値（すでに 13 桁にそろえて検査済み）。
    pub fn from_stored(s: String) -> Isbn {
        Isbn(s)
    }

    /// ハイフン・空白を除いた 13 桁か 10 桁のチェックディジットを確かめ、13 桁にそろえる。
    pub fn parse(raw: &str) -> Option<Isbn> {
        let s: String = raw
            .chars()
            .filter(|c| *c != '-' && !c.is_whitespace())
            .collect();
        let chars: Vec<char> = s.chars().collect();
        match chars.len() {
            13 => {
                if !chars.iter().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let d: Vec<u32> = chars.iter().map(|c| c.to_digit(10).unwrap()).collect();
                (isbn13_check(&d[..12]) == d[12]).then_some(Isbn(s))
            }
            10 => {
                let mut d = Vec::new();
                for (i, c) in chars.iter().enumerate() {
                    if c.is_ascii_digit() {
                        d.push(c.to_digit(10).unwrap());
                    } else if i == 9 && (*c == 'X' || *c == 'x') {
                        d.push(10);
                    } else {
                        return None;
                    }
                }
                let sum: u32 = d.iter().enumerate().map(|(i, v)| (10 - i as u32) * v).sum();
                if sum % 11 != 0 {
                    return None;
                }
                let mut d13 = vec![9, 7, 8];
                d13.extend_from_slice(&d[..9]);
                let check = isbn13_check(&d13);
                let mut out: String = d13
                    .iter()
                    .map(|v| char::from_digit(*v, 10).unwrap())
                    .collect();
                out.push(char::from_digit(check, 10).unwrap());
                Some(Isbn(out))
            }
            _ => None,
        }
    }
}

fn isbn13_check(d12: &[u32]) -> u32 {
    let sum: u32 = d12
        .iter()
        .enumerate()
        .map(|(i, v)| if i % 2 == 0 { *v } else { v * 3 })
        .sum();
    (10 - sum % 10) % 10
}

/// YYYY-MM-DD の、実在する日付か。
pub fn is_valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(|c| c.is_ascii_digit());
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let y: u32 = s[0..4].parse().unwrap();
    let m: u32 = s[5..7].parse().unwrap();
    let d: u32 = s[8..10].parse().unwrap();
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && d >= 1 && d <= days
}
