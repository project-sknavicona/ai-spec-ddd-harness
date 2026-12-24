//! Cedar のスキーマ（人が読む形式の `.cedarschema`）のコード解析。モジュールはファイル。
//! エンティティ型（entity）と共通型（type）の宣言だけを読む。スキーマには import が無いので、依存は無い。
//! JSON 形式のスキーマと、ポリシー（`.cedar`）は読まない。

use super::collector::{FactCollector, TypeDeclaration};
use super::cursor::{Cursor, first_char};
use super::token::{NameAt, Token, TokenKind};
use super::{CodeReading, ReadingInput};
use crate::foundation::domain::path::base;

const EXTENSION: &str = ".cedarschema";

/// 検査範囲の Cedar のスキーマを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let mut out = FactCollector::new(input, "cedar");
    for path in out.paths_with(&[EXTENSION]) {
        let Some((file, text)) = out.read_text(path) else { continue };
        let Some(place) = input.scope.place_of(path) else {
            out.count_unmapped(path);
            continue;
        };
        let name = base(path);
        if !out.module(path, &place, name.strip_suffix(EXTENSION).unwrap_or(name), &file) {
            continue;
        }
        for t in declared_types(&lex(&text)) {
            out.type_declared(path, &place, &file, TypeDeclaration { name: &t.name, line: t.line, members: None });
        }
    }
    out.finish("cedar")
}

/// 語に分ける。コメントは捨てる。
fn lex(src: &str) -> Vec<Token> {
    let mut at = Cursor::new(src);
    let mut out = vec![];
    while !at.at_end() {
        let (byte, line) = (at.peek(0), at.line);
        if byte.is_ascii_whitespace() {
            at.advance(1);
        } else if at.starts_with("//") {
            at.advance(at.find("\n"));
        } else if byte == b'"' {
            at.advance(1);
            out.push(Token::new(TokenKind::String, at.take(string_length(at.rest())), line));
            at.advance(1);
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            out.push(Token::new(TokenKind::Identifier, at.take_while(|b| b.is_ascii_alphanumeric() || b == b'_'), line));
        } else {
            out.push(Token::new(TokenKind::Symbol, at.take(first_char(at.rest()).1.max(1)), line));
        }
    }
    out
}

/// 閉じる `"` までの長さ。`\` の後の 1 バイトは、閉じる印とみなさない。
fn string_length(rest: &[u8]) -> usize {
    let mut n = 0;
    while n < rest.len() && rest[n] != b'"' {
        n += if rest[n] == b'\\' { 2 } else { 1 };
    }
    n
}

/// エンティティ型と共通型の名前。
/// 宣言の先頭の語だけを見るので、属性の名前が entity や type でも、宣言と取り違えない。
fn declared_types(tokens: &[Token]) -> Vec<NameAt> {
    let is = |i: usize, text: &str| tokens.get(i).is_some_and(|t| t.is_symbol(text));
    let name = |i: usize| tokens.get(i).filter(|t| t.is_identifier()).map(|t| NameAt { name: t.text.clone(), line: t.line });
    let mut out = vec![];
    let mut i = 0;
    while let Some(t) = tokens.get(i) {
        match t.text.as_str() {
            // 注釈（@doc("…") など）
            "@" if t.kind == TokenKind::Symbol => {
                i += 2;
                if is(i, "(") {
                    i = after_declaration(tokens, i + 1) + 1;
                }
            }
            // 名前空間を閉じる } など
            _ if !t.is_identifier() => i += 1,
            "namespace" => {
                while i < tokens.len() && !is(i, "{") {
                    i += 1;
                }
                i += 1;
            }
            // 名前は , で並べて書ける
            "entity" => {
                let mut name_at = i + 1;
                while let Some(found) = name(name_at) {
                    out.push(found);
                    if !is(name_at + 1, ",") {
                        break;
                    }
                    name_at += 2;
                }
                i = after_declaration(tokens, i + 1);
            }
            "type" => {
                out.extend(name(i + 1).filter(|_| is(i + 2, "=")));
                i = after_declaration(tokens, i + 1);
            }
            _ => i = after_declaration(tokens, i + 1),
        }
    }
    out
}

/// かっこの外の `;` の次の位置。その前に外側のかっこが閉じたら、閉じかっこの位置。
fn after_declaration(tokens: &[Token], from: usize) -> usize {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().skip(from).filter(|(_, t)| t.kind == TokenKind::Symbol) {
        match t.text.as_str() {
            "{" | "[" | "(" => depth += 1,
            "}" | "]" | ")" if depth == 0 => return i,
            "}" | "]" | ")" => depth -= 1,
            ";" if depth == 0 => return i + 1,
            _ => {}
        }
    }
    tokens.len()
}
