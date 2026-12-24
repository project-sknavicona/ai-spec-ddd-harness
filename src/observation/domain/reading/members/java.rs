//! Java のクラス・インターフェース・レコードの項目。

use super::{BLOCK, Member, after_type_arguments, body_start, comma_separated, declarations, find_type, is_symbol_at, keyword_before};
use crate::observation::domain::reading::token::{Token, TokenKind, after_group, code_at};

/// 送受信の名前を書く注釈。
const WIRE_ANNOTATIONS: [&str; 3] = ["JsonProperty", "SerializedName", "JsonbProperty"];

pub fn read(code: &[Token], name: &str, line: usize) -> Option<Vec<Member>> {
    let name_at = find_type(code, name, line)?;
    match keyword_before(code, name_at) {
        "record" => {
            let open = after_type_arguments(code, name_at + 1)?;
            (code_at(code, open) == "(").then(|| comma_separated(code, open, nesting).iter().filter_map(|p| component(p)).collect())
        }
        "class" | "interface" => {
            let open = body_start(code, name_at + 1)?;
            Some(declarations(code, open, |_, t| t.is_symbol(";")).iter().filter_map(|d| field(d)).collect())
        }
        _ => None,
    }
}

/// クラスの本体の宣言のうち、フィールド。メソッドと static のものは読まない。
fn field(declaration: &[Token]) -> Option<Member> {
    if declaration.last().is_some_and(|t| t.is_symbol(BLOCK)) {
        return None;
    }
    let (start, wire) = annotations(declaration);
    let before_value: Vec<&Token> = declaration[start..].iter().take_while(|t| !t.is_symbol("=")).collect();
    let is_method_or_static = before_value.iter().any(|t| t.is_symbol("(") || (t.is_identifier() && t.text == "static"));
    if is_method_or_static || before_value.len() < 2 {
        return None;
    }
    before_value.into_iter().rev().find(|t| t.is_identifier()).map(|name| Member::at(name, wire))
}

/// レコードの部品の並びで、`,` を区切りとみなさないかっこ。
fn nesting(_before: &Token, symbol: &str) -> i32 {
    match symbol {
        "(" | "[" | "<" => 1,
        ")" | "]" | ">" => -1,
        _ => 0,
    }
}

/// レコードの部品（`型 名前`）。
fn component(part: &[Token]) -> Option<Member> {
    let (start, wire) = annotations(part);
    part[start..].iter().rev().find(|t| t.is_identifier()).map(|name| Member::at(name, wire))
}

/// 先頭の注釈（`@名前`・`@名前(…)`）の次の位置と、送受信の名前。
fn annotations(tokens: &[Token]) -> (usize, String) {
    let mut wire = String::new();
    let mut i = 0;
    while is_symbol_at(tokens, i, "@") {
        let start = i + 1;
        let length = tokens[start..].iter().take_while(|t| t.is_identifier() || t.is_symbol(".")).count();
        i = start + length;
        if !is_symbol_at(tokens, i, "(") {
            continue;
        }
        let end = after_group(tokens, i).unwrap_or(tokens.len());
        let has_wire = length > 0 && WIRE_ANNOTATIONS.contains(&tokens[i - 1].text.as_str());
        if let Some(value) = tokens[i..end].iter().find(|t| t.kind == TokenKind::String).filter(|_| has_wire) {
            wire = value.text.clone();
        }
        i = end;
    }
    (i, wire)
}
