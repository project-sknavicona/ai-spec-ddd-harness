//! ソースを先頭から読む位置と、文字の種類。どの言語の字句解析も使う。

use std::sync::LazyLock;

use regex::Regex;

/// ソースの読んでいる位置。バイトで進めるので、文字の途中に止まることがある。
pub struct Cursor<'a> {
    src: &'a [u8],
    pub pos: usize,
    pub line: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(src: &'a str) -> Cursor<'a> {
        Cursor { src: src.as_bytes(), pos: 0, line: 1 }
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.src.len()
    }

    /// 残りのバイト。
    pub fn rest(&self) -> &'a [u8] {
        &self.src[self.pos.min(self.src.len())..]
    }

    /// n 個先のバイト。無ければ 0。
    pub fn peek(&self, n: usize) -> u8 {
        self.src.get(self.pos + n).copied().unwrap_or(0)
    }

    pub fn starts_with(&self, text: &str) -> bool {
        self.rest().starts_with(text.as_bytes())
    }

    /// n バイト進む。途中の改行を数える。
    pub fn advance(&mut self, n: usize) {
        let passed = &self.rest()[..n.min(self.rest().len())];
        self.line += passed.iter().filter(|&&b| b == b'\n').count();
        self.pos += passed.len();
    }

    /// n バイト読んで進む。途中の改行を数える。
    pub fn take(&mut self, n: usize) -> String {
        let text = lossy(&self.rest()[..n.min(self.rest().len())]);
        self.advance(n);
        text
    }

    /// 条件に合うバイトが続く間、読んで進む。
    pub fn take_while(&mut self, condition: impl Fn(u8) -> bool) -> String {
        let n = self.rest().iter().take_while(|&&b| condition(b)).count();
        self.take(n)
    }

    /// 識別子の続きを読んで進む。
    pub fn take_identifier(&mut self, is_part: impl Fn(char) -> bool) -> String {
        let mut n = 0;
        while let (c, size @ 1..) = first_char(&self.rest()[n..])
            && is_part(c)
        {
            n += size;
        }
        self.take(n)
    }

    /// text の始まる位置（今の位置から数える）。無ければ、残りの長さ。
    pub fn find(&self, text: &str) -> usize {
        let rest = self.rest();
        rest.windows(text.len()).position(|w| w == text.as_bytes()).unwrap_or(rest.len())
    }
}

/// バイト列を文字列にする。文字の途中で切れた所は U+FFFD にする。
pub fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// 先頭の 1 文字と、そのバイト数。文字の途中なら U+FFFD と 1、空なら 0。
pub fn first_char(bytes: &[u8]) -> (char, usize) {
    let size = match bytes.first() {
        None => return (char::REPLACEMENT_CHARACTER, 0),
        Some(0x00..=0x7f) => 1,
        Some(0xc2..=0xdf) => 2,
        Some(0xe0..=0xef) => 3,
        Some(0xf0..=0xf4) => 4,
        Some(_) => return (char::REPLACEMENT_CHARACTER, 1),
    };
    let decoded = bytes.get(..size).and_then(|b| std::str::from_utf8(b).ok()).and_then(|s| s.chars().next());
    decoded.map_or((char::REPLACEMENT_CHARACTER, 1), |c| (c, size))
}

static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{L}$").expect("正規表現は正しい"));
static DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Nd}$").expect("正規表現は正しい"));

/// 文字（Unicode の一般カテゴリー L）か。標準の `is_alphabetic` は、L ではない文字も含むので使わない。
pub fn is_letter(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_alphabetic() } else { LETTER.is_match(c.encode_utf8(&mut [0; 4])) }
}

/// 数字（Unicode の一般カテゴリー Nd）か。
pub fn is_digit(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_digit() } else { DIGIT.is_match(c.encode_utf8(&mut [0; 4])) }
}

/// 識別子の始まりになる文字か。
pub fn starts_word(c: char) -> bool {
    c == '_' || is_letter(c)
}

/// 識別子の 2 文字目からに使える文字か。
pub fn continues_word(c: char) -> bool {
    starts_word(c) || is_digit(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_follow_the_general_category() {
        assert!(is_letter('ー') && is_letter('注') && is_digit('０'));
        assert!(!is_letter('〇') && !is_letter('、') && !is_digit('一'));
    }

    #[test]
    fn a_position_inside_a_character_is_one_byte() {
        let bytes = "あ".as_bytes();
        assert_eq!((first_char(bytes), first_char(&bytes[1..]), first_char(b"")), (('あ', 3), ('\u{FFFD}', 1), ('\u{FFFD}', 0)));
    }
}
