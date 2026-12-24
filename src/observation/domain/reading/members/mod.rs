//! 型の項目（フィールド・プロパティ）の読み取り。外部のシステムの約束の項目と、翻訳する層の型を照合するのに使う。
//!
//! 読むのは、型の本体に直接書いた項目だけ。継承・埋め込み・別の型から合成した項目は読まない。
//! 送受信のときの名前（wire）は、次の書き方から読む。
//!
//! | 言語 | 書き方 |
//! |---|---|
//! | Go | タグの `json:"名前"`（`-` の項目は送受信しないので読まない） |
//! | Java | `@JsonProperty("名前")`・`@SerializedName("名前")`・`@JsonbProperty("名前")` |
//! | Rust | `#[serde(rename = "名前")]` |
//! | Python | `Field(alias="名前")` |
//! | TypeScript | 書き方が無い（プロパティの名前が、そのまま送受信の名前になる） |
//!
//! どの言語の `read` も、コメントを除いた語の列と、型の名前とその行を受け取る（Python だけはソースの行から読む）。
//! 項目を持つ形の型でなければ None を返す。

pub mod go;
pub mod java;
pub mod python;
pub mod rust;
pub mod typescript;

use super::token::{Token, TokenKind, after_group, code_at};

/// 型の項目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// 送受信のときの名前。書いていなければ空
    pub wire: String,
    pub line: usize,
}

impl Member {
    fn at(token: &Token, wire: String) -> Member {
        Member { name: token.text.clone(), wire, line: token.line }
    }
}

/// 型の名前の位置。line の行にある、初めの同じ名前。
fn find_type(code: &[Token], name: &str, line: usize) -> Option<usize> {
    code.iter().position(|t| t.is_identifier() && t.text == name && t.line == line)
}

/// 型の名前の前の語（`class`・`struct` など）。
fn keyword_before(code: &[Token], name_at: usize) -> &str {
    name_at.checked_sub(1).map_or("", |i| code_at(code, i))
}

/// i 番目が `<` なら、対応する `>` の次の位置（`=>` と `->` の `>` は数えない）。`<` でなければ i のまま。
fn after_type_arguments(code: &[Token], i: usize) -> Option<usize> {
    if code_at(code, i) != "<" {
        return Some(i);
    }
    let mut depth = 0i32;
    for k in i..code.len() {
        match code_at(code, k) {
            "<" => depth += 1,
            ">" if !matches!(code_at(code, k - 1), "=" | "-") => {
                depth -= 1;
                if depth == 0 {
                    return Some(k + 1);
                }
            }
            "{" | ";" => return None,
            _ => {}
        }
    }
    None
}

/// 型の名前の後（型引数・継承など）を飛ばした、本体の `{` の位置。
fn body_start(code: &[Token], from: usize) -> Option<usize> {
    let mut i = from;
    while i < code.len() {
        match code_at(code, i) {
            "{" => return Some(i),
            ";" => return None,
            "(" | "[" => i = after_group(code, i)?,
            _ => i += 1,
        }
    }
    None
}

/// 前の語より後の行にある語か。前の語が無いか、空の文字列なら偽。
fn starts_line(before: Option<&Token>, t: &Token) -> bool {
    before.is_some_and(|b| !b.text.is_empty() && t.line > b.line)
}

/// 本体の中のブロック（メソッドの本体・入れ子の型）を 1 つに縮めた記号。
const BLOCK: &str = "{}";

/// 型の本体を、宣言ごとの語の列に分ける。separates（直前の語, 今の語）が真を返した所で分ける。
/// `;` と `,` は捨て、ほかの語は次の宣言の初めの語にする。ブロックは [`BLOCK`] に縮め、そこで宣言を終える。
fn declarations(code: &[Token], open: usize, separates: impl Fn(Option<&Token>, &Token) -> bool) -> Vec<Vec<Token>> {
    let mut out = vec![];
    let mut current: Vec<Token> = vec![];
    let mut depth = 0i32;
    let mut i = open + 1;
    while let Some(t) = code.get(i) {
        match (t.kind == TokenKind::Symbol).then_some(t.text.as_str()).unwrap_or("") {
            "}" if depth == 0 => break,
            "{" if depth == 0 => {
                current.push(Token::new(TokenKind::Symbol, BLOCK, t.line));
                out.push(std::mem::take(&mut current));
                let Some(next) = after_group(code, i) else { break };
                i = next;
                continue;
            }
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
        let separated = depth == 0 && separates(current.last(), t);
        if separated {
            out.push(std::mem::take(&mut current));
        }
        if !separated || !(t.is_symbol(";") || t.is_symbol(",")) {
            current.push(t.clone());
        }
        i += 1;
    }
    out.push(current);
    out.retain(|d| !d.is_empty());
    out
}

/// かっこの中（open の次から、対応する閉じかっこの前まで）を、一番外の `,` で分ける。閉じていなければ空。
/// nesting は、語（2 つ目）でかっこの深さがいくつ変わるか。1 つ目は前の語。
fn comma_separated(code: &[Token], open: usize, nesting: impl Fn(&Token, &str) -> i32) -> Vec<Vec<Token>> {
    let Some(end) = after_group(code, open) else { return vec![] };
    let mut parts = vec![];
    let mut current = vec![];
    let mut depth = 0i32;
    for i in open + 1..end - 1 {
        let t = &code[i];
        if t.kind == TokenKind::Symbol {
            depth += nesting(&code[i - 1], &t.text);
        }
        if depth == 0 && t.is_symbol(",") {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(t.clone());
        }
    }
    parts.push(current);
    parts
}

/// i 番目が text の記号か。
fn is_symbol_at(tokens: &[Token], i: usize, text: &str) -> bool {
    tokens.get(i).is_some_and(|t| t.is_symbol(text))
}
