//! Rust の字句解析。`::` とライフタイム（`'a`）は、それぞれ 1 つの記号にする。

use super::cursor::{Cursor, continues_word, first_char, lossy, starts_word};
use super::token::{Token, TokenKind};

/// 語に分ける。閉じていないコメントと文字列は、ファイルの終わりまでとする。
pub fn lex(src: &str) -> Vec<Token> {
    let mut at = Cursor::new(src);
    let mut out = vec![];
    while !at.at_end() {
        if at.peek(0).is_ascii_whitespace() {
            at.advance(1);
            continue;
        }
        let line = at.line;
        let (kind, text) = next(&mut at);
        out.push(Token::new(kind, text, line));
    }
    out
}

fn next(at: &mut Cursor) -> (TokenKind, String) {
    let rest = at.rest();
    if at.starts_with("//") {
        at.advance(2);
        return (TokenKind::Comment, at.take_while(|b| b != b'\n'));
    }
    if at.starts_with("/*") {
        return (TokenKind::Comment, block_comment(at));
    }
    if let Some((prefix, hashes)) = raw_string_start(rest) {
        at.advance(prefix + hashes + 1);
        let close = format!("\"{}", "#".repeat(hashes));
        let text = at.take(at.find(&close));
        at.advance(close.len());
        return (TokenKind::String, text);
    }
    match rest {
        [b'"', ..] => (TokenKind::String, quoted(at, 1)),
        [b'b' | b'c', b'"', ..] => (TokenKind::String, quoted(at, 2)),
        [b'b', b'\'', ..] => (TokenKind::String, character(at, 2)),
        [b'\'', b'\\', ..] => (TokenKind::String, character(at, 1)),
        [b'\'', after @ ..] => character_or_lifetime(at, after),
        [b'r', b'#', after @ ..] if starts_word(first_char(after).0) => {
            at.advance(2);
            (TokenKind::Identifier, format!("r#{}", at.take_identifier(continues_word)))
        }
        [b'0'..=b'9', ..] => (TokenKind::Number, number(at)),
        _ if starts_word(first_char(rest).0) => (TokenKind::Identifier, at.take_identifier(continues_word)),
        [b':', b':', ..] => (TokenKind::Symbol, at.take(2)),
        _ => (TokenKind::Symbol, at.take(first_char(rest).1)),
    }
}

/// 入れ子にできる `/* … */` の中身。
fn block_comment(at: &mut Cursor) -> String {
    let rest = at.rest();
    let mut depth = 0;
    let mut n = 0;
    while n < rest.len() {
        if rest[n..].starts_with(b"/*") {
            depth += 1;
            n += 2;
        } else if rest[n..].starts_with(b"*/") {
            depth -= 1;
            n += 2;
            if depth == 0 {
                break;
            }
        } else {
            n += 1;
        }
    }
    at.advance(n);
    lossy(&rest[2..if depth == 0 { n - 2 } else { n }])
}

/// 生の文字列（`r"…"`・`br#"…"#`・`cr"…"`）の始まりなら、接頭辞の長さと `#` の数。
fn raw_string_start(rest: &[u8]) -> Option<(usize, usize)> {
    let prefix = match rest {
        [b'b' | b'c', b'r', ..] => 2,
        [b'r', ..] => 1,
        _ => return None,
    };
    let hashes = rest[prefix..].iter().take_while(|&&b| b == b'#').count();
    (rest.get(prefix + hashes) == Some(&b'"')).then_some((prefix, hashes))
}

/// open バイトの始まりの印から、閉じる印（始まりの印の最後のバイトと同じ）までの中身。
/// `\` の後は、次のバイトをそのまま読む。
fn quoted(at: &mut Cursor, open: usize) -> String {
    let quote = at.peek(open - 1);
    at.advance(open);
    let mut content = vec![];
    while !at.at_end() {
        if at.peek(0) == quote {
            at.advance(1);
            break;
        }
        let escaped = at.peek(0) == b'\\' && at.rest().len() > 1;
        content.push(at.peek(usize::from(escaped)));
        at.advance(1 + usize::from(escaped));
    }
    lossy(&content)
}

/// 文字（`'a'`・`b'a'`）。0.9.19 と同じく、閉じていないときに飛ばした改行は、行に数えない。
fn character(at: &mut Cursor, open: usize) -> String {
    let line = at.line;
    let text = quoted(at, open);
    at.line = line;
    text
}

/// 文字か、ライフタイム（ラベルを含む）か、単独の `'`。
fn character_or_lifetime(at: &mut Cursor, after: &[u8]) -> (TokenKind, String) {
    let (c, size) = first_char(after);
    if size > 0 && after.get(size) == Some(&b'\'') && c != '\n' {
        at.advance(size + 2);
        return (TokenKind::String, c.to_string());
    }
    at.advance(1);
    let name = if size > 0 && starts_word(c) { at.take_identifier(continues_word) } else { String::new() };
    (TokenKind::Symbol, format!("'{name}"))
}

/// 数。`1..2` の `.` は含めない。
fn number(at: &mut Cursor) -> String {
    let rest = at.rest();
    let mut n = 0;
    while n < rest.len() {
        let (c, size) = first_char(&rest[n..]);
        let is_point = c == '.' && rest.get(n + 1).is_some_and(u8::is_ascii_digit);
        if !continues_word(c) && !is_point {
            break;
        }
        n += size;
    }
    at.take(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_comments_and_lifetimes() {
        let src = concat!(
            "let a = r#\"use crate::x; \"quoted\" \"#;\n",
            "/* outer /* use crate::y; */ still */ let b = 1..2;\n",
            "fn f<'a>(x: &'a str) { let c = '\\''; let d = 'x'; let e = b'\"'; 'outer: loop {} }\n",
            "let s = \"multi\nline use crate::z;\"; let t = br##\"a\"#b\"##;\n",
            "struct 注文 { r#type: u8 }\n",
        );
        let tokens = lex(src);
        let of = |kind: TokenKind| tokens.iter().filter(|t| t.kind == kind).map(|t| t.text.as_str()).collect::<Vec<_>>();
        assert_eq!(of(TokenKind::Identifier).join(" "), "let a let b fn f x str let c let d let e loop let s let t struct 注文 r#type u8");
        assert_eq!(of(TokenKind::String), ["use crate::x; \"quoted\" ", "'", "x", "\"", "multi\nline use crate::z;", "a\"#b"]);
        assert_eq!(of(TokenKind::Comment), [" outer /* use crate::y; */ still "]);
        assert_eq!(of(TokenKind::Number), ["1", "2"]);
        assert_eq!(of(TokenKind::Symbol).into_iter().filter(|s| s.starts_with('\'')).collect::<Vec<_>>(), ["'a", "'a", "'outer"]);
        assert_eq!(tokens.iter().find(|t| t.text == "注文").unwrap().line, 6);
    }
}
