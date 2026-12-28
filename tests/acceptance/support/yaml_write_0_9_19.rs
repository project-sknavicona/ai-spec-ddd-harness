//! 0.9.19 の YAML の書き出し。今の書き方と比較するために、改行を含む文字列の書き方を変える前のコードを残している。
//! 製品のコードに合わせて直さないこと。

use sdh::foundation::domain::yaml_scalar::{resolve_bool, resolve_float, resolve_int};
use sdh::foundation::domain::yaml_write::YamlValue;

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
        && s.contains('\n')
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
/// 数・真偽値・日付に読める文字列と制御文字を含む文字列は二重引用符、記号のために引用が要る文字列は単引用符で囲む。
fn scalar(s: &str) -> String {
    if reads_as_other_type(s) || s.chars().any(|c| c.is_control() && c != '\n') {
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
