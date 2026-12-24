//! YAML に複数行で書いた値（`>` と `|`）を、書いたときの箇条書きと改行に戻して HTML にする。
//! 読み込んだ値では、行が空白でつながっているため。

use std::collections::BTreeMap;

use super::escape::{esc, marked};
use crate::showcase::domain::materials::SourceText;
use crate::specification::domain::context_map::Basis;
use crate::specification::domain::vocabulary::basis_text;

/// 工程成果物のファイルにある、複数行の値。キーは読み込んだ後の値、値は元の行（字下げは除く）。
#[derive(Debug, Clone, Default)]
pub struct MultilineValues(BTreeMap<String, Vec<String>>);

impl MultilineValues {
    pub fn of(files: &[SourceText]) -> MultilineValues {
        let yaml = files.iter().filter(|file| file.path.ends_with(".yaml") || file.path.ends_with(".yml"));
        MultilineValues(yaml.flat_map(|file| values_in(&file.text)).collect())
    }

    /// 値の HTML。複数行で書いた値なら、元の行に戻す。
    pub fn text(&self, value: &str) -> String {
        self.0.get(value.trim_end_matches('\n')).map_or_else(|| esc(value), |lines| prose_html(lines))
    }

    /// 値の HTML。空なら「―」。
    pub fn or_dash(&self, value: &str) -> String {
        if value.is_empty() { "―".into() } else { self.text(value) }
    }

    /// 理由の欄。根拠があれば、理由の下に添える。
    pub fn rationale(&self, rationale: &str, basis: &[Basis]) -> String {
        self.or_dash(rationale) + &basis_note(basis)
    }

    /// 要判断事項の文の HTML。複数行の値を中に引いていれば、その部分を囲みにする。
    pub fn quoted(&self, text: &str) -> String {
        let quoted = self.0.iter().filter(|(value, _)| text.contains(value.as_str())).max_by_key(|(value, _)| value.len());
        let Some((value, lines)) = quoted else { return marked(text) };
        let (before, after) = text.split_once(value.as_str()).unwrap_or((text, ""));
        // 「…」で囲んで引いていれば、括弧を囲みに置き換える
        let (before, after) = match (before.strip_suffix('「'), after.strip_prefix('」')) {
            (Some(before), Some(after)) => (before, after),
            _ => (before, after),
        };
        format!("{}<div class=\"quote\">{}</div>{}", marked(before), prose_html(lines), marked(after))
    }
}

/// 理由の下に添える根拠。無ければ空。
pub fn basis_note(basis: &[Basis]) -> String {
    if basis.is_empty() { String::new() } else { format!("<div class=\"dim\">根拠　{}</div>", esc(&basis_text(basis))) }
}

/// 行末が複数行の値の印（`key: >-`・`- |` など）なら、改行を残す書き方（`|`）か。
fn block_style(line: &str) -> Option<bool> {
    let line = line.find(" #").map_or(line, |at| line[..at].trim_end());
    let mark = line.rsplit(' ').next()?;
    let keeps_newlines = match mark.chars().next()? {
        '|' => true,
        '>' => false,
        _ => return None,
    };
    if !mark[1..].chars().all(|c| matches!(c, '+' | '-' | '0'..='9')) {
        return None;
    }
    let before = line[..line.len() - mark.len()].trim_end();
    (before.is_empty() || before.ends_with(':') || before == "-").then_some(keeps_newlines)
}

/// `>` の値の行を、YAML と同じ方法でつなぐ（空の行は改行、ほかは空白）。
fn fold(lines: &[String]) -> String {
    let mut value = String::new();
    for line in lines {
        if line.is_empty() {
            value.push('\n');
            continue;
        }
        if !value.is_empty() && !value.ends_with('\n') {
            value.push(' ');
        }
        value.push_str(line);
    }
    value
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// いちばん浅い行の字下げ。空の行は数えない。
fn shallowest<S: AsRef<str>>(lines: &[S]) -> usize {
    lines.iter().map(AsRef::as_ref).filter(|line| !line.is_empty()).map(indent_of).min().unwrap_or(0)
}

/// 2 行以上ある、複数行の値。
fn values_in(text: &str) -> BTreeMap<String, Vec<String>> {
    let lines: Vec<&str> = text.split('\n').map(|line| line.trim_end_matches('\r')).collect();
    let mut values = BTreeMap::new();
    let mut at = 0;
    while at < lines.len() {
        let head = lines[at];
        at += 1;
        let Some(keeps_newlines) = block_style(head.trim()) else { continue };
        let is_inside = |line: &&str| line.trim_end().is_empty() || indent_of(line.trim_end()) > indent_of(head);
        let mut body: Vec<&str> = lines[at..].iter().copied().take_while(|line| is_inside(line)).map(str::trim_end).collect();
        at += body.len();
        while body.last().is_some_and(|line| line.is_empty()) {
            body.pop();
        }
        if body.iter().filter(|line| !line.is_empty()).count() < 2 {
            continue;
        }
        // `|` では、いちばん浅い行より深い字下げは、値の一部として残す
        let common = shallowest(&body);
        let unindent = |line: &&str| if keeps_newlines { line.get(common..).unwrap_or("").to_string() } else { line.trim_start().to_string() };
        let body: Vec<String> = body.iter().map(unindent).collect();
        values.insert(if keeps_newlines { body.join("\n") } else { fold(&body) }, body);
    }
    values
}

/// 箇条書きの 1 項目として書いた行か（`(1)`・`①`・`1. `・`1）`・`- `・`・` で始まる）。
fn is_item(line: &str) -> bool {
    if line.starts_with("- ") || line.starts_with('・') || line.starts_with(|c: char| ('①'..='⑳').contains(&c)) {
        return true;
    }
    let opened = line.strip_prefix(['(', '（']);
    let number = opened.unwrap_or(line);
    let after = number.trim_start_matches(|c: char| c.is_ascii_digit());
    let closes = if opened.is_some() { after.starts_with([')', '）']) } else { after.starts_with(". ") || after.starts_with('）') };
    after.len() < number.len() && closes
}

/// 日本語の約物。前後に空白を入れない。
fn is_japanese_mark(c: char) -> bool {
    "、。，．・：；！？（）「」『』【】〔〕［］｛｝〈〉《》…‥ー〜".contains(c)
}

/// 折り返した行をつなぐ。英数字が隣り合うところだけ、空白を入れる。
fn join_line(text: &mut String, line: &str) {
    if let (Some(last), Some(first)) = (text.chars().last(), line.chars().next())
        && !is_japanese_mark(last)
        && !is_japanese_mark(first)
        && (last.is_ascii() || first.is_ascii())
    {
        text.push(' ');
    }
    text.push_str(line);
}

/// 行の HTML。字下げした行（画面に出る文字やコマンドなど）は、形のまま囲みにする。
pub fn prose_html(lines: &[String]) -> String {
    let mut html = String::new();
    let mut at = 0;
    while at < lines.len() {
        let start = at;
        let is_shaped = |i: usize| lines[i].starts_with(' ') || (i > start && lines[i].is_empty() && lines.get(i + 1).is_some_and(|next| next.starts_with(' ')));
        if lines[at].starts_with(' ') {
            while at < lines.len() && is_shaped(at) {
                at += 1;
            }
            let shaped = &lines[start..at];
            let common = shallowest(shaped);
            let text: Vec<&str> = shaped.iter().map(|line| line.get(common..).unwrap_or("")).collect();
            html.push_str(&format!("<pre class=\"verb\">{}</pre>", esc(&text.join("\n"))));
        } else {
            while at < lines.len() && !lines[at].starts_with(' ') {
                at += 1;
            }
            html.push_str(&paragraphs_html(&lines[start..at]));
        }
    }
    html
}

/// 箇条書きの行は 1 項目ずつ並べる。「。」で終わらない行には、次の行をつなぐ。
fn paragraphs_html(lines: &[String]) -> String {
    let mut parts: Vec<(bool, String)> = vec![];
    let mut starts_new = true;
    for line in lines {
        if line.is_empty() {
            starts_new = true;
            continue;
        }
        let item = is_item(line);
        match parts.last_mut() {
            Some((_, last)) if !starts_new && !item && !last.ends_with('。') => join_line(last, line),
            _ => parts.push((item, line.clone())),
        }
        starts_new = false;
    }
    let mut html = String::new();
    for group in parts.chunk_by(|a, b| a.0 == b.0) {
        let is_list = group[0].0;
        let wrap = |text: &str| if is_list { format!("<li>{}</li>", esc(text)) } else { format!("<div class=\"ln\">{}</div>", esc(text)) };
        let inside: String = group.iter().map(|(_, text)| wrap(text)).collect();
        html.push_str(&if is_list { format!("<ul class=\"items\">{inside}</ul>") } else { inside });
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> MultilineValues {
        MultilineValues::of(&[SourceText { path: "a.yaml".into(), text: text.into() }])
    }

    #[test]
    fn folded_items_become_a_list_again() {
        let values = of("a: >-\n  (1) 甲。\n  (2) 乙\n  の続き\nb: 1\n");
        assert_eq!(values.text("(1) 甲。 (2) 乙 の続き"), "<ul class=\"items\"><li>(1) 甲。</li><li>(2) 乙の続き</li></ul>");
        assert_eq!(values.text("ほかの値"), "ほかの値");
    }

    #[test]
    fn literal_values_keep_their_shape() {
        let values = of("a: |\n  画面:\n    $ sdh <x>\n");
        assert_eq!(values.text("画面:\n  $ sdh <x>\n"), "<div class=\"ln\">画面:</div><pre class=\"verb\">$ sdh &lt;x&gt;</pre>");
    }

    #[test]
    fn quoted_values_lose_their_brackets() {
        let values = of("a: >\n  一。\n  二。\n");
        assert_eq!(values.quoted("値「一。 二。」です"), "値<div class=\"quote\"><div class=\"ln\">一。</div><div class=\"ln\">二。</div></div>です");
    }
}
