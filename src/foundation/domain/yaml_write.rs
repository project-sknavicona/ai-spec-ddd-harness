//! YAML の書き出し。引用符の付け方とインデントを、0.9.19 と同じバイト列にする（POL-0102-SAME-BYTES）。
//!
//! 改行を含む文字列のうち、0.9.19 の書き方では読み直しても元に戻らないものだけは、二重引用符で囲んで 1 行に書く。
//! 0.9.19 は、一覧の要素の 2 行目以降をインデントせずに書き、記録を読めなくしていた。

use super::yaml_scalar::{resolve_bool, resolve_float, resolve_int};

/// 書き出す値。
///
/// ```
/// use sdh::foundation::domain::yaml_write::{YamlValue, emit};
/// let v = YamlValue::map([("at", "2026-11-22".into()), ("round", 1.into()), ("files", YamlValue::Seq(vec![]))]);
/// assert_eq!(emit(&v), "at: \"2026-11-22\"\nround: 1\nfiles: []\n");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum YamlValue {
    Str(String),
    Int(i64),
    Bool(bool),
    Seq(Vec<YamlValue>),
    /// 項目は、入れた順に書く。
    Map(Vec<(String, YamlValue)>),
}

impl YamlValue {
    /// 項目を渡した順のまま書く表。
    pub fn map<K: Into<String>>(items: impl IntoIterator<Item = (K, YamlValue)>) -> YamlValue {
        YamlValue::Map(items.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// 文字列の一覧。
    pub fn strs<S: AsRef<str>>(items: &[S]) -> YamlValue {
        YamlValue::Seq(items.iter().map(|s| s.as_ref().into()).collect())
    }
}

impl From<&str> for YamlValue {
    fn from(s: &str) -> Self {
        YamlValue::Str(s.into())
    }
}

impl From<String> for YamlValue {
    fn from(s: String) -> Self {
        YamlValue::Str(s)
    }
}

impl From<i64> for YamlValue {
    fn from(i: i64) -> Self {
        YamlValue::Int(i)
    }
}

impl From<bool> for YamlValue {
    fn from(b: bool) -> Self {
        YamlValue::Bool(b)
    }
}

/// YAML の文字列にする。最後に改行が 1 つ付く。
pub fn emit(v: &YamlValue) -> String {
    let mut out = String::new();
    match nested(v) {
        Some(block) => write_block(&mut out, block, 0, 0),
        None => {
            out.push_str(&one_line(v));
            out.push('\n');
        }
    }
    out
}

/// 1 行に書けない値（空でない一覧と表）。
enum Block<'a> {
    Seq(&'a [YamlValue]),
    Map(&'a [(String, YamlValue)]),
}

fn nested(v: &YamlValue) -> Option<Block<'_>> {
    match v {
        YamlValue::Seq(items) if !items.is_empty() => Some(Block::Seq(items)),
        YamlValue::Map(items) if !items.is_empty() => Some(Block::Map(items)),
        _ => None,
    }
}

/// 一覧か表を書く。最初の行だけは、インデントを first_indent にする（`- ` の右に続けて書くときは 0）。
fn write_block(out: &mut String, block: Block, first_indent: usize, indent: usize) {
    let pad = |i: usize| " ".repeat(if i == 0 { first_indent } else { indent });
    match block {
        Block::Seq(items) => {
            for (i, x) in items.iter().enumerate() {
                out.push_str(&pad(i));
                out.push_str("- ");
                match nested(x) {
                    Some(b) => write_block(out, b, 0, indent + 2),
                    None => {
                        out.push_str(&one_line(x));
                        out.push('\n');
                    }
                }
            }
        }
        Block::Map(items) => {
            for (i, (key, x)) in items.iter().enumerate() {
                out.push_str(&pad(i));
                out.push_str(&scalar(key));
                out.push(':');
                write_map_value(out, x, indent + 4);
            }
        }
    }
}

/// 表の値（`:` の右）を書く。indent は、次の行から書くときのインデント。
fn write_map_value(out: &mut String, x: &YamlValue, indent: usize) {
    if let Some(b) = nested(x) {
        out.push('\n');
        write_block(out, b, indent, indent);
        return;
    }
    if let YamlValue::Str(s) = x
        && reads_back_as_block(s)
    {
        out.push_str(if s.ends_with('\n') { " |\n" } else { " |-\n" });
        for line in s.trim_end_matches('\n').split('\n') {
            if !line.is_empty() {
                out.push_str(&" ".repeat(indent));
                out.push_str(line);
            }
            out.push('\n');
        }
        return;
    }
    out.push(' ');
    out.push_str(&one_line(x));
    out.push('\n');
}

/// 複数行の形（`|` か `|-`）で書いて、読み直すと元に戻る文字列か。NUL は、読むときにファイルの終わりとして扱われる。
fn reads_back_as_block(s: &str) -> bool {
    let is_indent_kept = !s.trim_start_matches('\n').starts_with(' ');
    s.contains('\n') && s != "\n" && is_indent_kept && !s.ends_with("\n\n") && !s.contains(['\r', '\0'])
}

fn one_line(v: &YamlValue) -> String {
    match v {
        YamlValue::Str(s) => scalar(s),
        YamlValue::Int(i) => i.to_string(),
        YamlValue::Bool(b) => b.to_string(),
        YamlValue::Seq(_) => "[]".into(),
        YamlValue::Map(_) => "{}".into(),
    }
}

/// 文字列 1 つを、必要なら引用符を付けて書く。
/// 数・真偽値・日付に読める文字列と、改行などの制御文字を含む文字列は二重引用符、記号のために引用が要る文字列は単引用符で囲む。
pub fn scalar(s: &str) -> String {
    if reads_as_other_type(s) || s.chars().any(char::is_control) {
        double_quoted(s)
    } else if needs_single_quotes(s) {
        format!("'{}'", s.replace('\'', "''"))
    } else {
        s.to_string()
    }
}

/// 引用符が無いと、文字列以外の型（古い YAML の真偽値と日付を含む）に読めるか。
fn reads_as_other_type(s: &str) -> bool {
    const WORDS: &[&str] = &[
        "", "~", "null", "Null", "NULL", "y", "Y", "yes", "Yes", "YES", "n", "N", "no", "No", "NO", "on", "On", "ON", "off", "Off", "OFF",
    ];
    WORDS.contains(&s) || resolve_int(s).is_some() || resolve_float(s).is_some() || resolve_bool(s).is_some() || starts_with_date(s)
}

/// `2026-12-31` の形で始まるか。
fn starts_with_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && [0, 1, 2, 3, 5, 6].iter().all(|&i| b[i].is_ascii_digit())
}

fn needs_single_quotes(s: &str) -> bool {
    let mut chars = s.chars();
    let bad_start = match chars.next() {
        Some(c) if " #,[]{}&*!|>'\"%@`".contains(c) => true,
        Some('-' | '?' | ':') => matches!(chars.next(), None | Some(' ')),
        _ => false,
    };
    bad_start || s.ends_with([' ', ':']) || s.contains(": ") || s.contains(" #")
}

fn double_quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\x{:02X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_lists_and_empty_values() {
        let v = YamlValue::Seq(vec![
            YamlValue::Seq(vec![1.into(), YamlValue::map([("a", true.into()), ("b", YamlValue::strs(&["x"]))])]),
            YamlValue::map([("e", YamlValue::Map(vec![])), ("t", "あ\n\nい".into())]),
        ]);
        assert_eq!(emit(&v), "- - 1\n  - a: true\n    b:\n        - x\n- e: {}\n  t: |-\n      あ\n\n      い\n");
        assert_eq!(emit(&YamlValue::Seq(vec![])), "[]\n");
        assert_eq!(emit(&"a: b".into()), "'a: b'\n");
    }
}
