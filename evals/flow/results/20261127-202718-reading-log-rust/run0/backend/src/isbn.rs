//! ISBN の決まり：ハイフン・空白を除いた 10 桁か 13 桁で、検査用の数字を確かめ、13 桁に直して保存する。

/// 受け付けた ISBN を 13 桁にそろえて返す。誤りは、日本語の説明を返す。
pub fn normalize(input: &str) -> Result<String, String> {
    let s: String = input.chars().filter(|c| *c != '-' && *c != ' ' && *c != '\t').collect();
    let chars: Vec<char> = s.chars().collect();
    match chars.len() {
        13 if chars.iter().all(|c| c.is_ascii_digit()) => {
            let digits: Vec<u32> = chars.iter().map(|c| c.to_digit(10).unwrap()).collect();
            if digits[12] == check13(&digits[..12]) {
                Ok(s)
            } else {
                Err("ISBN のチェックディジットが合いません".to_string())
            }
        }
        10 if chars[..9].iter().all(|c| c.is_ascii_digit())
            && (chars[9].is_ascii_digit() || chars[9] == 'X' || chars[9] == 'x') =>
        {
            let mut sum = 0;
            for (i, c) in chars.iter().enumerate() {
                let v = if i == 9 && (*c == 'X' || *c == 'x') { 10 } else { c.to_digit(10).unwrap() };
                sum += v * (10 - i as u32);
            }
            if sum % 11 != 0 {
                return Err("ISBN のチェックディジットが合いません".to_string());
            }
            let mut digits: Vec<u32> = vec![9, 7, 8];
            digits.extend(chars[..9].iter().map(|c| c.to_digit(10).unwrap()));
            let check = check13(&digits);
            let mut out: String = digits.iter().map(|d| char::from_digit(*d, 10).unwrap()).collect();
            out.push(char::from_digit(check, 10).unwrap());
            Ok(out)
        }
        _ => Err("ISBN は、ハイフン・空白を除いた 10 桁か 13 桁の半角の数字で書いてください".to_string()),
    }
}

fn check13(first12: &[u32]) -> u32 {
    let sum: u32 = first12.iter().enumerate().map(|(i, d)| if i % 2 == 0 { *d } else { d * 3 }).sum();
    (10 - sum % 10) % 10
}
