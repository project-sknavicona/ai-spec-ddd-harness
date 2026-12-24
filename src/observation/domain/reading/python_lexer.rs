//! Python の字句解析。

use super::cursor::{Cursor, continues_word, first_char, lossy, starts_word};
use super::token::{Token, TokenKind};

/// 語に分ける。閉じていない三重引用符の文字列は、ファイルの終わりまでとする。
pub fn lex(src: &str) -> Vec<Token> {
    let mut at = Cursor::new(src);
    let mut out: Vec<Token> = vec![];
    let mut depth = 0usize;
    while !at.at_end() {
        let (byte, line) = (at.peek(0), at.line);
        match byte {
            b'\n' => {
                if depth == 0 && out.last().is_some_and(|t| t.kind != TokenKind::Newline) {
                    out.push(Token::new(TokenKind::Newline, "", line));
                }
                at.advance(1);
            }
            b'\\' if at.peek(1) == b'\n' => at.advance(2),
            b' ' | b'\t' | b'\r' | 0x0c => at.advance(1),
            b'#' => {
                at.advance(1);
                out.push(Token::new(TokenKind::Comment, at.take_while(|b| b != b'\n'), line));
            }
            _ if let Some(prefix) = string_prefix(at.rest()) => {
                at.advance(prefix);
                out.push(Token::new(TokenKind::String, string(&mut at), line));
            }
            _ if starts_word(first_char(at.rest()).0) => out.push(Token::new(TokenKind::Identifier, at.take_identifier(continues_word), line)),
            b'0'..=b'9' => {
                let rest = at.rest();
                let n = (0..rest.len()).take_while(|&i| rest[i] == b'.' || continues_word(first_char(&rest[i..]).0)).count();
                out.push(Token::new(TokenKind::Number, at.take(n), line));
            }
            _ => {
                match byte {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                out.push(Token::new(TokenKind::Symbol, char::from(byte), line));
                at.advance(1);
            }
        }
    }
    out
}

/// 文字列の始まりなら、引用符の前の接頭辞（r・b・f・u の 3 つまで）の長さ。
fn string_prefix(rest: &[u8]) -> Option<usize> {
    let n = rest.iter().take(3).take_while(|b| b"rRbBuUfF".contains(b)).count();
    matches!(rest.get(n), Some(b'"' | b'\'')).then_some(n)
}

/// 引用符から始まる文字列の中身。
fn string(at: &mut Cursor) -> String {
    let quote = at.peek(0);
    let triple = lossy(&[quote; 3]);
    if at.starts_with(&triple) {
        at.advance(3);
        let text = at.take(at.find(&triple));
        at.advance(3);
        return text;
    }
    let line = at.line;
    at.advance(1);
    let mut content = vec![];
    while !at.at_end() && at.peek(0) != quote && at.peek(0) != b'\n' {
        let escaped = at.peek(0) == b'\\' && at.rest().len() > 1;
        content.push(at.peek(usize::from(escaped)));
        at.advance(1 + usize::from(escaped));
    }
    if at.peek(0) == quote {
        at.advance(1);
    }
    // 0.9.19 と同じく、文字列の中の `\` で継続した改行は、行に数えない
    at.line = line;
    lossy(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_logical_lines() {
        let tokens = lex("x = rb'import a'\ny = (1,\n 2)\nz = \"\"\"a\nb\"\"\" \\\n + 1\nclass 注文: pass\n");
        let words: Vec<&str> = tokens.iter().filter(|t| t.is_identifier()).map(|t| t.text.as_str()).collect();
        assert_eq!(words, ["x", "y", "z", "class", "注文", "pass"]);
        assert_eq!(tokens.iter().filter(|t| t.kind == TokenKind::Newline).count(), 4);
        assert_eq!(tokens.iter().find(|t| t.text == "注文").unwrap().line, 7);
    }
}
