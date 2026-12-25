//! ページを読む量と、数字の折り返し。

use std::sync::LazyLock;

use regex::{Captures, Regex};

/// 1 分に読む字数。
const CHARS_PER_MINUTE: f64 = 500.0;

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("字数の正規表現は正しい")
}

/// 見える文字の数。畳んだ囲みは、見出しだけを数える。空白は数えない。
pub fn visible_chars(html: &str) -> usize {
    static DETAILS: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<details(?:\s[^>]*)?>\s*<summary[^>]*>(.*?)</summary>.*?</details>"));
    let summary_if_folded = |c: &Captures| {
        let tag = c[0].split('>').next().unwrap_or("");
        if tag.contains(" open") { c[0].to_string() } else { c[1].to_string() }
    };
    all_chars(&DETAILS.replace_all(html, summary_if_folded))
}

/// 畳んだ囲みをすべて開いたときの文字の数。
pub fn all_chars(html: &str) -> usize {
    static NOT_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<(script|style|svg|title)\b.*?</(script|style|svg|title)>|<[^>]+>"));
    NOT_TEXT.replace_all(html, "").chars().filter(|c| !c.is_whitespace()).count()
}

/// 字数と、読む時間。
pub fn reading_time(chars: usize) -> String {
    let minutes = (chars as f64 / CHARS_PER_MINUTE).ceil().max(1.0) as usize;
    format!("約 {} 字（読むのに約 {minutes} 分）", grouped(chars))
}

/// 3 桁ごとに区切った数。
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// 数字と日本語の間の空白を、折り返さない空白にする。タグ・スクリプト・コードの中は変えない。
pub fn glue_numbers(html: &str) -> String {
    static KEPT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<(script|style|pre|code)\b.*?</(script|style|pre|code)>|<[^>]+>"));
    static AFTER: LazyLock<Regex> = LazyLock::new(|| pattern(r"([0-9０-９]) ([^\x00-\x7F])"));
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| pattern(r"([^\x00-\x7F]) ([0-9０-９])"));
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    for kept in KEPT.find_iter(html) {
        let text = AFTER.replace_all(&html[last..kept.start()], "$1\u{a0}$2");
        out.push_str(&BEFORE.replace_all(&text, "$1\u{a0}$2"));
        out.push_str(kept.as_str());
        last = kept.end();
    }
    out + &html[last..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_text_is_not_counted_as_visible() {
        let html = "<p>あ い</p><details><summary>う</summary>えお</details><details class=\"x\" open><summary>か</summary>き</details>";
        assert_eq!((visible_chars(html), all_chars(html)), (5, 7));
        assert_eq!(reading_time(12_345), "約 12,345 字（読むのに約 25 分）");
    }

    #[test]
    fn numbers_stay_with_their_units() {
        assert_eq!(glue_numbers("全部で 3 件 <code>第 1 項</code>"), "全部で\u{a0}3\u{a0}件 <code>第 1 項</code>");
    }
}
