//! Go の構造体の項目。

use super::{BLOCK, Member, declarations, find_type, is_symbol_at, starts_line};
use crate::observation::domain::reading::token::{Token, TokenKind, after_group, code_at, is_identifier_at};

/// `type 名前 [型引数] struct { … }` の項目。
pub fn read(code: &[Token], name: &str, line: usize) -> Option<Vec<Member>> {
    let mut i = find_type(code, name, line)? + 1;
    if code_at(code, i) == "[" {
        i = after_group(code, i)?;
    }
    if (code_at(code, i), code_at(code, i + 1)) != ("struct", "{") {
        return None;
    }
    let separates = |before: Option<&Token>, t: &Token| t.is_symbol(";") || starts_line(before, t);
    Some(declarations(code, i + 1, separates).iter().flat_map(|d| members_of(d)).collect())
}

/// `名前[, 名前] 型 [タグ]`。名前の後に型が無いもの（埋め込み）は読まない。
fn members_of(declaration: &[Token]) -> Vec<Member> {
    let mut names = vec![];
    let mut i = 0;
    while is_identifier_at(declaration, i) {
        names.push(&declaration[i]);
        if !is_symbol_at(declaration, i + 1, ",") {
            i += 1;
            break;
        }
        i += 2;
    }
    if i >= declaration.len() || is_symbol_at(declaration, i, BLOCK) {
        return vec![];
    }
    let tag = declaration.last().filter(|t| t.kind == TokenKind::String).map_or("", |t| &t.text);
    match json_name(tag).unwrap_or("") {
        "-" => vec![],
        wire => names.into_iter().map(|n| Member::at(n, wire.to_string())).collect(),
    }
}

/// タグの `json:"名前,omitempty"` の名前。
fn json_name(tag: &str) -> Option<&str> {
    let (_, rest) = tag.split_once("json:\"")?;
    let (value, _) = rest.split_once('"')?;
    value.split(',').next()
}
