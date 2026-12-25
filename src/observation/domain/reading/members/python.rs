//! Python のクラスの項目。

use std::sync::LazyLock;

use regex::Regex;

use super::Member;

static ALIAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"alias\s*=\s*["']([^"']+)["']"#).expect("正規表現は正しい"));

/// 項目の名前としては読まない語（`else:` など）。
const KEYWORDS: [&str; 12] = ["def", "class", "async", "if", "for", "while", "with", "try", "else", "elif", "except", "finally"];
const TRIPLE_QUOTES: [&str; 2] = ["\"\"\"", "'''"];

/// line の行にあるクラスの、本体の直下の `名前: 型 [= 既定値]`（dataclass・pydantic・TypedDict の書き方）。
pub fn read(src: &str, line: usize) -> Option<Vec<Member>> {
    let lines: Vec<&str> = src.lines().collect();
    let head = lines.get(line.checked_sub(1)?)?;
    if !head.trim_start().starts_with("class ") {
        return None;
    }
    let mut body_indent = None;
    let mut open_quote: Option<&str> = None;
    let mut out = vec![];
    for (i, raw) in lines.iter().enumerate().skip(line) {
        let text = raw.trim();
        if let Some(quote) = open_quote {
            open_quote = open_quote.filter(|_| !text.contains(quote));
            continue;
        }
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if indent(raw) <= indent(head) {
            break;
        }
        if indent(raw) != *body_indent.get_or_insert(indent(raw)) {
            continue;
        }
        if let Some((quote, rest)) = TRIPLE_QUOTES.iter().find_map(|q| Some((*q, text.strip_prefix(q)?))) {
            open_quote = (!rest.contains(quote)).then_some(quote);
            continue;
        }
        out.extend(annotated(text, i + 1));
    }
    Some(out)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// `名前: 型` の形の行の項目。
fn annotated(text: &str, line: usize) -> Option<Member> {
    let end = text.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    let rest = rest.trim_start();
    let is_annotation = rest.starts_with(':') && !rest.starts_with(":=");
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) || !is_annotation || KEYWORDS.contains(&name) {
        return None;
    }
    let wire = ALIAS.captures(rest).map_or(String::new(), |c| c[1].to_string());
    Some(Member { name: name.to_string(), wire, line })
}
