//! 行番号つきの YAML の木と、型への読み込み、書き出し。
//!
//! Go 版（go.yaml.in/yaml/v3 の Node）と同じく、要素ごとの行を持つ。
//! 仕様の形の検査（知らない項目・必須の項目・理由の抜け）と、ID・名前の位置に使う。

use std::collections::BTreeMap;
use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser};
use yaml_rust2::scanner::{Marker, TScalarStyle};

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Scalar,
    Seq,
    Map,
    Alias,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub kind: Kind,
    /// 1 から数える行。
    pub line: usize,
    /// スカラーの値。
    pub value: String,
    /// スカラーが引用符なし（plain）か。
    pub plain: bool,
    /// 明示した型（例 "!!str"）。
    pub tag: Option<String>,
    /// Seq の要素、Map のキーと値（交互）。
    pub content: Vec<Node>,
}

impl Node {
    fn new(kind: Kind, line: usize) -> Node {
        Node { kind, line, value: String::new(), plain: true, tag: None, content: vec![] }
    }

    /// null か（Go の !!null に当たる）。
    pub fn is_null(&self) -> bool {
        if self.kind != Kind::Scalar {
            return false;
        }
        if let Some(t) = &self.tag {
            return t == "!!null" || t == "tag:yaml.org,2002:null";
        }
        self.plain && matches!(self.value.as_str(), "" | "~" | "null" | "Null" | "NULL")
    }

    /// Map のキーと値の組。
    pub fn pairs(&self) -> impl Iterator<Item = (&Node, &Node)> {
        self.content.chunks(2).filter(|c| c.len() == 2).map(|c| (&c[0], &c[1]))
    }

    /// Map から値を引く。
    pub fn get(&self, key: &str) -> Option<&Node> {
        if self.kind != Kind::Map {
            return None;
        }
        self.pairs().find(|(k, _)| k.value == key).map(|(_, v)| v)
    }

    /// Go の型の名前（エラーの文面用）。
    fn tag_name(&self) -> &'static str {
        match self.kind {
            Kind::Seq => "!!seq",
            Kind::Map => "!!map",
            Kind::Alias => "!!alias",
            Kind::Scalar => {
                if self.is_null() {
                    "!!null"
                } else if !self.plain {
                    "!!str"
                } else if resolve_int(&self.value).is_some() {
                    "!!int"
                } else if resolve_float(&self.value).is_some() {
                    "!!float"
                } else if resolve_bool(&self.value).is_some() {
                    "!!bool"
                } else {
                    "!!str"
                }
            }
        }
    }
}

/// YAML を読み、最初の文書の根を返す。中身が無ければ None。
pub fn parse(src: &str) -> Result<Option<Node>, String> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src); // BOM（Windows のエディターが先頭に付ける印）
    let mut b = Builder { stack: vec![], docs: vec![] };
    let mut p = Parser::new_from_str(src);
    p.load(&mut b, false).map_err(|e| {
        let m = e.marker();
        format!("line {}: {}", m.line(), e.info())
    })?;
    Ok(b.docs.into_iter().next())
}

struct Builder {
    stack: Vec<Node>,
    docs: Vec<Node>,
}

impl Builder {
    fn push_value(&mut self, n: Node) {
        match self.stack.last_mut() {
            Some(parent) => parent.content.push(n),
            None => self.docs.push(n),
        }
    }
}

fn tag_str(t: &Option<yaml_rust2::parser::Tag>) -> Option<String> {
    t.as_ref().map(|t| {
        if t.handle == "tag:yaml.org,2002:" || t.handle == "!!" {
            format!("!!{}", t.suffix)
        } else {
            format!("{}{}", t.handle, t.suffix)
        }
    })
}

impl MarkedEventReceiver for Builder {
    fn on_event(&mut self, ev: Event, mark: Marker) {
        let line = mark.line();
        match ev {
            Event::Scalar(v, style, _, tag) => {
                let mut n = Node::new(Kind::Scalar, line);
                n.value = v;
                n.plain = style == TScalarStyle::Plain;
                n.tag = tag_str(&tag);
                self.push_value(n);
            }
            Event::Alias(_) => self.push_value(Node::new(Kind::Alias, line)),
            Event::SequenceStart(_, tag) => {
                let mut n = Node::new(Kind::Seq, line);
                n.tag = tag_str(&tag);
                self.stack.push(n);
            }
            Event::MappingStart(_, tag) => {
                let mut n = Node::new(Kind::Map, line);
                n.tag = tag_str(&tag);
                self.stack.push(n);
            }
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some(mut n) = self.stack.pop() {
                    // 区切りのマッピングの行は、最初のキーの行に合わせる（Go の yaml.v3 と同じ）
                    if n.kind == Kind::Map
                        && let Some(first) = n.content.first()
                        && first.line > n.line
                    {
                        n.line = first.line;
                    }
                    self.push_value(n);
                }
            }
            _ => {}
        }
    }
}

// ---- 値の解決（YAML 1.2 のコアスキーマに、Go の yaml.v3 が受け付ける形を足したもの） ----

pub fn resolve_int(s: &str) -> Option<i64> {
    let t = s.replace('_', "");
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b.to_string()),
        None => (false, t.strip_prefix('+').unwrap_or(&t).to_string()),
    };
    if body.is_empty() {
        return None;
    }
    let v = if let Some(h) = body.strip_prefix("0x") {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(o) = body.strip_prefix("0o") {
        i64::from_str_radix(o, 8).ok()?
    } else if let Some(b) = body.strip_prefix("0b") {
        i64::from_str_radix(b, 2).ok()?
    } else if body.bytes().all(|c| c.is_ascii_digit()) {
        body.parse::<i64>().ok()?
    } else {
        return None;
    };
    Some(if neg { -v } else { v })
}

pub fn resolve_float(s: &str) -> Option<f64> {
    match s {
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => return Some(f64::INFINITY),
        "-.inf" | "-.Inf" | "-.INF" => return Some(f64::NEG_INFINITY),
        ".nan" | ".NaN" | ".NAN" => return Some(f64::NAN),
        _ => {}
    }
    let t = s.replace('_', "");
    let ok = !t.is_empty()
        && t.bytes().any(|c| c.is_ascii_digit())
        && t.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+' | b'e' | b'E'));
    if !ok {
        return None;
    }
    t.parse::<f64>().ok()
}

pub fn resolve_bool(s: &str) -> Option<bool> {
    match s {
        "true" | "True" | "TRUE" => Some(true),
        "false" | "False" | "FALSE" => Some(false),
        _ => None,
    }
}

// ---- 型への読み込み ----

/// 読み込みの型の誤り（行と文面）。
#[derive(Debug, Clone)]
pub struct TypeError {
    pub line: usize,
    pub message: String,
}

fn type_error(n: &Node, into: &str) -> TypeError {
    let shown = if n.kind == Kind::Scalar { format!(" `{}`", n.value) } else { String::new() };
    TypeError { line: n.line, message: format!("line {}: cannot unmarshal {}{} into {}", n.line, n.tag_name(), shown, into) }
}

/// YAML の木から読み込める型。null は既定値になる（Go と同じ）。
pub trait FromNode: Sized + Default {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self;
}

impl FromNode for String {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        match n.kind {
            Kind::Scalar if n.is_null() => String::new(),
            Kind::Scalar => n.value.clone(),
            _ => {
                errs.push(type_error(n, "string"));
                String::new()
            }
        }
    }
}

macro_rules! int_from_node {
    ($t:ty, $name:expr) => {
        impl FromNode for $t {
            fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
                if n.is_null() {
                    return 0;
                }
                let v = if n.kind == Kind::Scalar && n.plain { resolve_int(&n.value) } else { None };
                match v.and_then(|v| <$t>::try_from(v).ok()) {
                    Some(v) => v,
                    None => {
                        // Go は、整数で表せる浮動小数（1.0 など）も受け付ける
                        if n.kind == Kind::Scalar && n.plain {
                            if let Some(f) = resolve_float(&n.value) {
                                if f.fract() == 0.0 && f.is_finite() {
                                    return f as $t;
                                }
                            }
                        }
                        errs.push(type_error(n, $name));
                        0
                    }
                }
            }
        }
    };
}
int_from_node!(i64, "int64");
int_from_node!(i32, "int");
int_from_node!(usize, "uint");

impl FromNode for f64 {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if n.is_null() {
            return 0.0;
        }
        if n.kind == Kind::Scalar && n.plain {
            if let Some(i) = resolve_int(&n.value) {
                return i as f64;
            }
            if let Some(f) = resolve_float(&n.value) {
                return f;
            }
        }
        errs.push(type_error(n, "float64"));
        0.0
    }
}

impl FromNode for bool {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if n.is_null() {
            return false;
        }
        if n.kind == Kind::Scalar && n.plain
            && let Some(b) = resolve_bool(&n.value) {
                return b;
            }
        errs.push(type_error(n, "bool"));
        false
    }
}

impl<T: FromNode> FromNode for Vec<T> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        match n.kind {
            Kind::Seq => n.content.iter().map(|c| T::from_node(c, errs)).collect(),
            _ if n.is_null() => vec![],
            _ => {
                errs.push(type_error(n, "[]T"));
                vec![]
            }
        }
    }
}

impl<T: FromNode> FromNode for Option<T> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if n.is_null() { None } else { Some(T::from_node(n, errs)) }
    }
}

impl<T: FromNode> FromNode for Box<T> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        Box::new(T::from_node(n, errs))
    }
}

impl<V: FromNode> FromNode for BTreeMap<String, V> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        match n.kind {
            Kind::Map => n.pairs().map(|(k, v)| (k.value.clone(), V::from_node(v, errs))).collect(),
            _ if n.is_null() => BTreeMap::new(),
            _ => {
                errs.push(type_error(n, "map[string]T"));
                BTreeMap::new()
            }
        }
    }
}

/// 文字列から読む。
pub fn from_str<T: FromNode>(src: &str) -> Result<T, String> {
    let Some(n) = parse(src)? else {
        return Ok(T::default());
    };
    let mut errs = vec![];
    let v = T::from_node(&n, &mut errs);
    if let Some(e) = errs.first() {
        return Err(e.message.clone());
    }
    Ok(v)
}

/// 構造体の項目を読む（マクロから使う）。
pub fn field<T: FromNode>(n: &Node, key: &str, errs: &mut Vec<TypeError>) -> T {
    match n.get(key) {
        Some(v) => T::from_node(v, errs),
        None => T::default(),
    }
}

/// 構造体を読み込めるようにする。
/// `yaml_struct!(Record { format: String = "format", ... });`
#[macro_export]
macro_rules! yaml_struct {
    ($name:ident { $($f:ident : $t:ty = $key:expr),* $(,)? }) => {
        impl $crate::yaml::FromNode for $name {
            fn from_node(n: &$crate::yaml::Node, errs: &mut Vec<$crate::yaml::TypeError>) -> Self {
                if n.kind != $crate::yaml::Kind::Map {
                    if !n.is_null() {
                        errs.push($crate::yaml::TypeError {
                            line: n.line,
                            message: format!("line {}: cannot unmarshal into {}", n.line, stringify!($name)),
                        });
                    }
                    return Self::default();
                }
                $name { $($f: $crate::yaml::field(n, $key, errs)),* }
            }
        }
    };
}

// ---- 書き出し（Go の yaml.v3 の Marshal に近い形：字下げ 4） ----

/// 書き出す値。オブジェクトは書いた順。
#[derive(Debug, Clone)]
pub enum Out {
    Str(String),
    Int(i64),
    Bool(bool),
    Seq(Vec<Out>),
    Map(Vec<(String, Out)>),
}

/// YAML の文字列に書く。
pub fn emit(v: &Out) -> String {
    let mut s = String::new();
    emit_block(&mut s, v, 0);
    s
}

fn emit_block(s: &mut String, v: &Out, indent: usize) {
    match v {
        Out::Map(kv) => {
            if kv.is_empty() {
                s.push_str("{}\n");
            }
            for (k, x) in kv {
                pad(s, indent);
                s.push_str(&scalar(k));
                s.push(':');
                emit_after_key(s, x, indent);
            }
        }
        Out::Seq(xs) => {
            if xs.is_empty() {
                s.push_str("[]\n");
            }
            for x in xs {
                pad(s, indent);
                s.push_str("- ");
                emit_item(s, x, indent + 2);
            }
        }
        _ => {
            s.push_str(&inline(v));
            s.push('\n');
        }
    }
}

fn emit_after_key(s: &mut String, x: &Out, indent: usize) {
    match x {
        Out::Map(kv) if !kv.is_empty() => {
            s.push('\n');
            emit_block(s, x, indent + 4);
        }
        Out::Seq(xs) if !xs.is_empty() => {
            s.push('\n');
            emit_block(s, x, indent + 4);
        }
        Out::Str(t) if t.contains('\n') => {
            s.push_str(" |");
            if !t.ends_with('\n') {
                s.push('-');
            }
            s.push('\n');
            for l in t.trim_end_matches('\n').split('\n') {
                if !l.is_empty() {
                    pad(s, indent + 4);
                    s.push_str(l);
                }
                s.push('\n');
            }
        }
        _ => {
            s.push(' ');
            s.push_str(&inline(x));
            s.push('\n');
        }
    }
}

/// 列の要素（"- " の後）。マップは最初のキーを同じ行に書く。
fn emit_item(s: &mut String, x: &Out, indent: usize) {
    match x {
        Out::Map(kv) if !kv.is_empty() => {
            for (i, (k, v)) in kv.iter().enumerate() {
                if i > 0 {
                    pad(s, indent);
                }
                s.push_str(&scalar(k));
                s.push(':');
                emit_after_key(s, v, indent);
            }
        }
        Out::Seq(xs) if !xs.is_empty() => {
            for (i, v) in xs.iter().enumerate() {
                if i > 0 {
                    pad(s, indent);
                }
                s.push_str("- ");
                emit_item(s, v, indent + 2);
            }
        }
        _ => {
            s.push_str(&inline(x));
            s.push('\n');
        }
    }
}

fn pad(s: &mut String, n: usize) {
    for _ in 0..n {
        s.push(' ');
    }
}

fn inline(v: &Out) -> String {
    match v {
        Out::Str(t) => scalar(t),
        Out::Int(i) => i.to_string(),
        Out::Bool(b) => b.to_string(),
        Out::Seq(xs) if xs.is_empty() => "[]".into(),
        Out::Map(kv) if kv.is_empty() => "{}".into(),
        _ => unreachable!("入れ子はブロックで書く"),
    }
}

/// 文字列を、読み直したときに同じ文字列になるように書く（Go の yaml.v3 と同じ引用の決まり）。
/// 別の型に読める文字列・制御文字を含む文字列は二重引用符、plain に書けない文字列は単引用符で書く。
pub fn scalar(t: &str) -> String {
    let other_type = t.is_empty()
        || resolve_int(t).is_some()
        || resolve_float(t).is_some()
        || resolve_bool(t).is_some()
        || matches!(
            t,
            "~" | "null" | "Null" | "NULL" | "y" | "Y" | "yes" | "Yes" | "YES" | "n" | "N" | "no" | "No" | "NO" | "on" | "On" | "ON"
                | "off" | "Off" | "OFF"
        )
        || looks_like_timestamp(t);
    if other_type || t.chars().any(|c| c.is_control() && c != '\n') {
        let mut s = String::from("\"");
        for c in t.chars() {
            match c {
                '"' => s.push_str("\\\""),
                '\\' => s.push_str("\\\\"),
                '\n' => s.push_str("\\n"),
                '\t' => s.push_str("\\t"),
                c if c.is_control() => s.push_str(&format!("\\x{:02X}", c as u32)),
                c => s.push(c),
            }
        }
        s.push('"');
        return s;
    }
    let first = t.chars().next().unwrap_or(' ');
    let second = t.chars().nth(1);
    let indicator = matches!(first, '#' | ',' | '[' | ']' | '{' | '}' | '&' | '*' | '!' | '|' | '>' | '\'' | '"' | '%' | '@' | '`')
        || (matches!(first, '-' | '?' | ':') && matches!(second, None | Some(' ')));
    let plain_ok = !indicator
        && !t.starts_with(' ')
        && !t.ends_with(' ')
        && !t.contains(": ")
        && !t.contains(" #")
        && !t.ends_with(':');
    if plain_ok {
        return t.to_string();
    }
    format!("'{}'", t.replace('\'', "''"))
}

fn looks_like_timestamp(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() >= 10 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b'-' && b[5..7].iter().all(u8::is_ascii_digit) && b[7] == b'-'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default, Debug)]
    #[allow(dead_code)]
    struct FileBlob {
        path: String,
        blob: String,
    }
    yaml_struct!(FileBlob { path: String = "path", blob: String = "blob" });

    #[derive(Default, Debug)]
    #[allow(dead_code)]
    struct Rec {
        format: String,
        n: i32,
        files: Vec<FileBlob>,
    }
    yaml_struct!(Rec { format: String = "format", n: i32 = "n", files: Vec<FileBlob> = "files" });

    #[test]
    fn lines_and_types() {
        let src = "format: a\nn: x\nfiles:\n    - path: p\n      blob: b\n";
        let n = parse(src).unwrap().unwrap();
        assert_eq!(n.line, 1);
        let files = n.get("files").unwrap();
        assert_eq!(files.content[0].line, 4);
        assert_eq!(files.content[0].get("blob").unwrap().line, 5);
        let mut errs = vec![];
        let r = Rec::from_node(&n, &mut errs);
        assert_eq!(r.files[0].blob, "b");
        assert_eq!(errs.len(), 1);
        assert!(errs[0].message.starts_with("line 2: cannot unmarshal !!str `x` into int"), "{}", errs[0].message);
    }

    #[test]
    fn emit_like_go() {
        let v = Out::Map(vec![
            ("format".into(), Out::Str("sdh/signoff@1".into())),
            ("at".into(), Out::Str("2026-11-22T15:51:48Z".into())),
            ("tool_version".into(), Out::Str("0.1.0".into())),
            (
                "files".into(),
                Out::Seq(vec![Out::Map(vec![("path".into(), Out::Str("a".into())), ("blob".into(), Out::Str("b".into()))])]),
            ),
        ]);
        assert_eq!(
            emit(&v),
            "format: sdh/signoff@1\nat: \"2026-11-22T15:51:48Z\"\ntool_version: 0.1.0\nfiles:\n    - path: a\n      blob: b\n"
        );
    }

    /// Go の yaml.v3 で確かめた書き方。
    #[test]
    fn scalar_like_go() {
        let cases = [
            ("", "\"\""),
            ("a", "a"),
            ("m: x", "'m: x'"),
            ("a #b", "'a #b'"),
            ("-a", "-a"),
            ("- a", "'- a'"),
            ("a:", "'a:'"),
            ("a:b", "a:b"),
            ("1", "\"1\""),
            ("true", "\"true\""),
            ("yes", "\"yes\""),
            ("2026-11-22T15:51:48Z", "\"2026-11-22T15:51:48Z\""),
            ("0.1.0", "0.1.0"),
            (" a", "' a'"),
            ("#a", "'#a'"),
            ("@a", "'@a'"),
            ("a'b", "a'b"),
            ("注文：x", "注文：x"),
            ("[a]", "'[a]'"),
            ("?a", "?a"),
            (",a", "',a'"),
            ("ab\tc", "\"ab\\tc\""),
            ("0x1F", "\"0x1F\""),
            ("1e3", "\"1e3\""),
            ("No", "\"No\""),
            ("spec/x.yaml:12", "spec/x.yaml:12"),
        ];
        for (input, want) in cases {
            assert_eq!(scalar(input), want, "{input:?}");
        }
    }
}
