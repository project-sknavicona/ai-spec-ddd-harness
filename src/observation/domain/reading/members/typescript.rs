//! TypeScript のインターフェース・クラス・オブジェクトの型の項目。

use super::{BLOCK, Member, after_type_arguments, body_start, declarations, find_type, is_symbol_at, keyword_before, starts_line};
use crate::observation::domain::reading::token::{Token, TokenKind, after_group, code_at};

const MODIFIERS: [&str; 7] = ["readonly", "public", "private", "protected", "declare", "override", "abstract"];

pub fn read(code: &[Token], name: &str, line: usize) -> Option<Vec<Member>> {
    let name_at = find_type(code, name, line)?;
    let open = match keyword_before(code, name_at) {
        "type" => {
            let i = after_type_arguments(code, name_at + 1)?;
            if (code_at(code, i), code_at(code, i + 1)) != ("=", "{") {
                return None;
            }
            i + 1
        }
        "class" | "interface" => body_start(code, name_at + 1)?,
        _ => return None,
    };
    Some(declarations(code, open, separates).iter().filter_map(|d| property(d)).collect())
}

/// `;` と `,` と、行の変わり目で分ける。型の続きになる記号の後の行は分けない。
fn separates(before: Option<&Token>, t: &Token) -> bool {
    let continues = before.is_some_and(|b| b.is_symbol(":") || b.is_symbol("|") || b.is_symbol("&"));
    t.is_symbol(";") || t.is_symbol(",") || (starts_line(before, t) && !continues)
}

/// `[修飾] 名前[?]: 型` か `名前 = 値`。メソッドと static のものは読まない。
fn property(declaration: &[Token]) -> Option<Member> {
    let mut i = 0;
    while is_symbol_at(declaration, i, "@") {
        i += 2;
        if is_symbol_at(declaration, i, "(") {
            i = after_group(declaration, i).unwrap_or(declaration.len());
        }
    }
    let is_word = |i: usize, words: &[&str]| declaration.get(i).is_some_and(|t| t.is_identifier() && words.contains(&t.text.as_str()));
    if is_word(i, &["static"]) {
        return None;
    }
    while i + 1 < declaration.len() && is_word(i, &MODIFIERS) {
        i += 1;
    }
    let name = declaration.get(i).filter(|t| matches!(t.kind, TokenKind::Identifier | TokenKind::String))?;
    i += 1;
    if is_symbol_at(declaration, i, "?") || is_symbol_at(declaration, i, "!") {
        i += 1;
    }
    let has_value = is_symbol_at(declaration, i, "=") && !declaration.iter().any(|t| t.is_symbol(BLOCK));
    (is_symbol_at(declaration, i, ":") || has_value).then(|| Member::at(name, String::new()))
}
