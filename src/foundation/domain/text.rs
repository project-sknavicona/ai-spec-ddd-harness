//! 文字列の小さな処理。

/// 二重引用符で囲む。引用符・`\`・制御文字は `\n` などの形にし、日本語はそのまま書く。
/// メッセージの中で、利用者が書いた値を示すときに使う。
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{b}' => out.push_str("\\v"),
            '\u{c}' => out.push_str("\\f"),
            c if c.is_ascii_control() => out.push_str(&format!("\\x{:02x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 先頭から offset バイト目が何行目か（1 から数える）。offset が長さを越えれば、最後の行。
pub fn line_at(s: &str, offset: usize) -> usize {
    let head = &s.as_bytes()[..offset.min(s.len())];
    head.iter().filter(|&&c| c == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_control_characters() {
        assert_eq!(quote("注文"), "\"注文\"");
        assert_eq!(quote("a\"b\\\n\u{7}\u{1}\u{7f}"), "\"a\\\"b\\\\\\n\\a\\x01\\x7f\"");
    }

    #[test]
    fn line_numbers_start_at_one() {
        assert_eq!((line_at("a\nb\n", 0), line_at("a\nb\n", 2), line_at("a\nb\n", 99)), (1, 2, 3));
    }
}
