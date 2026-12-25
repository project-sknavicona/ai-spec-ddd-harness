//! 引用符の無い YAML の値を、整数・小数・真偽値として読む決まり。
//! 読むときと、書くときに引用符が要るかを決めるときの両方で使う。

/// 整数として読む。`0x`・`0o`・`0b` と、桁の区切りの `_` も読む。
pub fn resolve_int(s: &str) -> Option<i64> {
    let t = s.replace('_', "");
    let (negative, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t.strip_prefix('+').unwrap_or(&t)),
    };
    let (radix, digits) = match body.get(..2) {
        Some("0x") => (16, &body[2..]),
        Some("0o") => (8, &body[2..]),
        Some("0b") => (2, &body[2..]),
        _ if body.bytes().all(|c| c.is_ascii_digit()) => (10, body),
        _ => return None,
    };
    let v = i64::from_str_radix(digits, radix).ok()?;
    Some(if negative { v.wrapping_neg() } else { v })
}

/// 小数として読む。`.inf`・`-.inf`・`.nan` と、桁の区切りの `_` も読む。
pub fn resolve_float(s: &str) -> Option<f64> {
    match s {
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => return Some(f64::INFINITY),
        "-.inf" | "-.Inf" | "-.INF" => return Some(f64::NEG_INFINITY),
        ".nan" | ".NaN" | ".NAN" => return Some(f64::NAN),
        _ => {}
    }
    let t = s.replace('_', "");
    // inf や nan という語は、数にしない
    let has_digit = t.bytes().any(|c| c.is_ascii_digit());
    let only_number_chars = t.bytes().all(|c| matches!(c, b'0'..=b'9' | b'.' | b'-' | b'+' | b'e' | b'E'));
    if has_digit && only_number_chars { t.parse().ok() } else { None }
}

/// 真偽値として読む。yes・no・on・off は真偽値にしない。
pub fn resolve_bool(s: &str) -> Option<bool> {
    match s {
        "true" | "True" | "TRUE" => Some(true),
        "false" | "False" | "FALSE" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers() {
        let cases = [("-0x10", Some(-16)), ("+7", Some(7)), ("1_0", Some(10)), ("", None), ("-", None), ("1.0", None), ("0x", None), ("あ", None)];
        for (s, want) in cases {
            assert_eq!(resolve_int(s), want, "{s:?}");
        }
    }

    #[test]
    fn floats() {
        let cases = [("1e3", Some(1000.0)), ("-1_0.5", Some(-10.5)), ("-.inf", Some(f64::NEG_INFINITY)), ("inf", None), ("nan", None), ("0.1.0", None), ("e", None)];
        for (s, want) in cases {
            assert_eq!(resolve_float(s), want, "{s:?}");
        }
        assert!(resolve_float(".nan").unwrap().is_nan());
    }
}
