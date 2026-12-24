//! Rust の構造体の項目。

use super::{Member, after_type_arguments, comma_separated, find_type, is_symbol_at, keyword_before};
use crate::observation::domain::reading::token::{Token, TokenKind, after_group, code_at, text_at};

/// `struct 名前<…> where … { … }` の項目。タプル構造体と、項目の無い構造体は None。
pub fn read(code: &[Token], name: &str, line: usize) -> Option<Vec<Member>> {
    let name_at = find_type(code, name, line)?;
    if keyword_before(code, name_at) != "struct" {
        return None;
    }
    let mut i = after_type_arguments(code, name_at + 1)?;
    if code_at(code, i) == "where" {
        while i < code.len() && !matches!(code_at(code, i), "{" | ";") {
            i += 1;
        }
    }
    (code_at(code, i) == "{").then(|| comma_separated(code, i, nesting).iter().filter_map(|p| member(p)).collect())
}

/// 項目の並びで、`,` を区切りとみなさないかっこ。`->` と `=>` の `>` は、型引数の終わりではない。
fn nesting(before: &Token, symbol: &str) -> i32 {
    match symbol {
        "(" | "[" | "{" | "<" => 1,
        ">" if matches!(before.text.as_str(), "-" | "=") => 0,
        ")" | "]" | "}" | ">" => -1,
        _ => 0,
    }
}

/// `[#[…]] [pub[(…)]] 名前: 型`。
fn member(part: &[Token]) -> Option<Member> {
    let mut wire = String::new();
    let mut i = 0;
    while is_symbol_at(part, i, "#") {
        let end = if is_symbol_at(part, i + 1, "[") { after_group(part, i + 1).unwrap_or(part.len()) } else { i + 1 };
        if let Some(name) = serde_rename(&part[i..end]) {
            wire = name;
        }
        i = end;
    }
    if text_at(part, i) == "pub" {
        i += 1;
        if is_symbol_at(part, i, "(") {
            i = after_group(part, i).unwrap_or(part.len());
        }
    }
    let name = part.get(i).filter(|t| t.is_identifier() && is_symbol_at(part, i + 1, ":"))?;
    Some(Member { name: name.text.trim_start_matches("r#").to_string(), wire, line: name.line })
}

/// 属性 `#[serde(rename = "名前")]` の名前。
fn serde_rename(attribute: &[Token]) -> Option<String> {
    let word = |text: &str| attribute.iter().position(|t| t.is_identifier() && t.text == text);
    word("serde")?;
    attribute[word("rename")?..].iter().find(|t| t.kind == TokenKind::String).map(|t| t.text.clone())
}
