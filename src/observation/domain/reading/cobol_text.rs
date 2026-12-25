//! NetCOBOL のソースを、注記と継続を処理した行と、語にする。登録集の置き換え（REPLACING）もここで当てる。

use crate::observation::domain::encoding::decode;

/// ソースの 1 行。number は、もとのファイルの行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CobolLine {
    pub number: usize,
    pub text: String,
}

/// 固定形式の、標識欄の位置（7 桁目）と、プログラムの部分の終わり（72 桁目）。
const INDICATOR: usize = 6;
const AREA_END: usize = 72;

/// ソースを行に分け、注記を除き、継続行を前の行につなぐ。
///
/// 固定形式では、1〜6 桁目と 73 桁目から後を捨て、7 桁目が `*`・`/`・`D` の行を読まない。
/// 桁はバイトで数えるので（Shift_JIS の日本語は 2 桁）、文字コードは桁を切った後に直す。
pub fn lines(bytes: &[u8], encoding: &str, is_free: bool) -> Result<Vec<CobolLine>, String> {
    let mut out: Vec<CobolLine> = vec![];
    for (i, mut line) in bytes.split(|&b| b == b'\n').enumerate() {
        while let Some(shorter) = line.strip_suffix(b"\r") {
            line = shorter;
        }
        let (indicator, area) = match line {
            _ if is_free => (b' ', line),
            _ if line.len() <= INDICATOR => continue,
            _ => (line[INDICATOR], &line[INDICATOR + 1..line.len().min(AREA_END)]),
        };
        let text = decode(area, encoding)?;
        let text = without_inline_comment(&text);
        match (indicator, out.last_mut()) {
            (b'*' | b'/' | b'D' | b'd', _) => {}
            (b'-', Some(last)) => {
                let rest = text.trim_start_matches(' ');
                // 継続した定数の、再開の引用符
                let rest = rest.strip_prefix(['\'', '"']).unwrap_or(rest);
                last.text = format!("{}{rest}", last.text.trim_end_matches(' '));
            }
            _ => out.push(CobolLine { number: i + 1, text: text.to_string() }),
        }
    }
    Ok(out)
}

/// 定数の外の `*>` から後を除く。
fn without_inline_comment(text: &str) -> &str {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if matches!(c, '\'' | '"') => quote = Some(c),
            None if text[i..].starts_with("*>") => return &text[..i],
            None => {}
        }
    }
    text
}

/// COBOL の語。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CobolWord {
    pub text: String,
    /// 定数（引用符で囲んだもの）か
    pub is_literal: bool,
    pub line: usize,
}

impl CobolWord {
    /// 予約語 keyword か。大文字と小文字は区別しない。
    pub fn is(&self, keyword: &str) -> bool {
        !self.is_literal && self.text.eq_ignore_ascii_case(keyword)
    }
}

/// 行を語に分ける。空白か行末の前の `.` は、文の終わりとして 1 つの語にする。
pub fn words(lines: &[CobolLine]) -> Vec<CobolWord> {
    let mut out = vec![];
    for line in lines {
        let mut rest = line.text.as_str();
        while let Some(first) = rest.chars().next() {
            let (text, is_literal, length) = match first {
                ' ' | '\t' | ',' | ';' => {
                    rest = &rest[1..];
                    continue;
                }
                '\'' | '"' => {
                    let (text, length) = literal(rest, first);
                    (text, true, length)
                }
                '(' | ')' => (first.to_string(), false, 1),
                _ if ends_sentence(rest) => (".".to_string(), false, 1),
                _ => {
                    let is_end = |(i, c): (usize, char)| " \t,;()'\"".contains(c) || ends_sentence(&rest[i..]);
                    let length = rest.char_indices().find(|&at| is_end(at)).map_or(rest.len(), |(i, _)| i);
                    (rest[..length].to_string(), false, length)
                }
            };
            out.push(CobolWord { text, is_literal, line: line.number });
            rest = &rest[length..];
        }
    }
    out
}

fn ends_sentence(rest: &str) -> bool {
    rest == "." || rest.starts_with(". ")
}

/// 定数の中身と、読んだ長さ。引用符を 2 つ重ねると、引用符 1 つになる。
fn literal(rest: &str, quote: char) -> (String, usize) {
    let mut text = String::new();
    let mut chars = rest.char_indices().skip(1).peekable();
    while let Some((i, c)) = chars.next() {
        if c == quote && chars.next_if(|(_, next)| *next == quote).is_none() {
            return (text, i + 1);
        }
        text.push(c);
    }
    (text, rest.len())
}

/// 1 文字ずつ大文字にする。2 文字になる文字（ß など）は変えない。
pub fn upper(text: &str) -> String {
    let one = |c: char| {
        let mut upper = c.to_uppercase();
        upper.next().filter(|_| upper.next().is_none()).unwrap_or(c)
    };
    text.chars().map(one).collect()
}

/// REPLACING の置き換え 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

/// COPY の引数から、`REPLACING ==a== BY ==b==`・`REPLACING a BY b` の置き換えを読む。
pub fn replacements(words: &[CobolWord]) -> Vec<Replacement> {
    let mut out = vec![];
    let Some(mut at) = words.iter().skip(1).position(|w| w.is("REPLACING")).map(|i| i + 2) else { return out };
    while at + 1 < words.len() {
        let (from, by) = operand(words, at);
        if !words.get(by).is_some_and(|w| w.is("BY")) {
            break;
        }
        let (to, next) = operand(words, by + 1);
        out.push(Replacement { from, to });
        at = next;
    }
    out
}

/// at から始まる、`==…==` で囲んだ文か 1 語と、次の位置。
fn operand(words: &[CobolWord], at: usize) -> (String, usize) {
    let Some(first) = words.get(at) else { return (String::new(), at) };
    let Some(opened) = first.text.strip_prefix("==") else { return (first.text.clone(), at + 1) };
    if let Some(text) = opened.strip_suffix("==") {
        return (text.to_string(), at + 1);
    }
    let mut parts: Vec<&str> = vec![opened];
    let mut next = at + 1;
    while let Some(word) = words.get(next) {
        next += 1;
        let last = word.text.strip_suffix("==");
        parts.push(last.unwrap_or(&word.text));
        if last.is_some() {
            break;
        }
    }
    parts.retain(|part| !part.is_empty());
    (parts.join(" "), next)
}

/// 置き換えを、書いた順に当てる。
pub fn replace_all(text: &str, replacements: &[Replacement]) -> String {
    replacements.iter().fold(text.to_string(), |text, r| replace(&text, r))
}

/// 語の境目を守って置き換える。大文字と小文字は区別しない。
/// `:TAG:` の形（両端がコロン）は、語の一部を置き換える書き方なので、境目を調べない。
fn replace(text: &str, Replacement { from, to }: &Replacement) -> String {
    let (upper_text, from) = (upper(text), upper(from));
    // 大文字にして長さが変わる文字があると、位置がずれるので置き換えない
    if from.is_empty() || upper_text.len() != text.len() {
        return text.to_string();
    }
    let is_partial = from.len() > 2 && from.starts_with(':') && from.ends_with(':');
    let is_word = |b: Option<&u8>| b.is_some_and(|b| matches!(b, b'-' | b'_' | b'0'..=b'9' | b'A'..=b'Z' | 0x80..));
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    while let Some(start) = upper_text[at..].find(&from).map(|i| at + i) {
        let end = start + from.len();
        let before = start.checked_sub(1).and_then(|i| upper_text.as_bytes().get(i));
        if is_partial || !(is_word(before) || is_word(upper_text.as_bytes().get(end))) {
            out.push_str(text.get(copied..start).unwrap_or(""));
            out.push_str(to);
            copied = end;
            at = end;
        } else {
            at = start + upper_text[start..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.push_str(text.get(copied..).unwrap_or(""));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 桁はバイトで数える。日本語は Shift_JIS で 1 文字 2 桁。
    #[test]
    fn fixed_columns_are_counted_in_bytes() {
        let mut src = encoding_rs::SHIFT_JIS.encode("000100     DISPLAY \"請求書\".").0.into_owned();
        src.resize(72, b' ');
        src.extend_from_slice(b"CALL 'TAIL'\n000200*    CALL 'COMMENT'.\n000300     CALL 'REAL'.\n000400-    'X'.\n");
        let lines = lines(&src, "shift_jis", false).unwrap();
        let texts: Vec<&str> = lines.iter().map(|l| l.text.trim()).collect();
        assert_eq!(texts, ["DISPLAY \"請求書\".", "CALL 'REAL'.X'."]);
        assert_eq!(lines[1].number, 3);
    }

    #[test]
    fn replaces_words_and_tags() {
        let replaced = |text: &str, from: &str, to: &str| replace_all(text, &[Replacement { from: from.into(), to: to.into() }]);
        assert_eq!(replaced("INSERT INTO :P:_HEADER", ":P:", "INV"), "INSERT INTO INV_HEADER");
        assert_eq!(replaced("move ws-a TO WS-AB", "WS-A", "WS-X"), "move WS-X TO WS-AB");
    }

    #[test]
    fn literals_and_sentences() {
        let words = words(&[CobolLine { number: 7, text: "CALL 'A''B' USING X.Y (Z).".into() }]);
        let texts: Vec<(&str, bool)> = words.iter().map(|w| (w.text.as_str(), w.is_literal)).collect();
        assert_eq!(texts, [("CALL", false), ("A'B", true), ("USING", false), ("X.Y", false), ("(", false), ("Z", false), (")", false), (".", false)]);
    }
}
