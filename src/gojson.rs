//! Go の encoding/json と同じバイト列を出す JSON。
//!
//! 観測事実の ID（ハッシュ）と、適合テストの期待する結果が Go 版と一致するように、
//! 数値の書き方・文字の逃がし方・インデントを Go に合わせる。
//! 構造体はフィールドの順、マップ（[`Value::map`]）はキーの順に出す（Go の map と同じ）。

use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<Value>),
    /// 書いた順に出す（Go の構造体）。
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// キーを並べ替えたオブジェクト（Go の map）。
    pub fn map<I: IntoIterator<Item = (String, Value)>>(it: I) -> Value {
        let m: BTreeMap<String, Value> = it.into_iter().collect();
        Value::Obj(m.into_iter().collect())
    }
    pub fn str(s: impl Into<String>) -> Value {
        Value::Str(s.into())
    }
    pub fn strs<S: AsRef<str>>(xs: &[S]) -> Value {
        Value::Arr(xs.iter().map(|x| Value::Str(x.as_ref().to_string())).collect())
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }
}

/// JSON に変える型。
pub trait ToJson {
    fn to_json(&self) -> Value;
}

impl ToJson for Value {
    fn to_json(&self) -> Value {
        self.clone()
    }
}
impl ToJson for String {
    fn to_json(&self) -> Value {
        Value::Str(self.clone())
    }
}
impl ToJson for &str {
    fn to_json(&self) -> Value {
        Value::Str(self.to_string())
    }
}
impl ToJson for bool {
    fn to_json(&self) -> Value {
        Value::Bool(*self)
    }
}
impl ToJson for i64 {
    fn to_json(&self) -> Value {
        Value::Int(*self)
    }
}
impl ToJson for i32 {
    fn to_json(&self) -> Value {
        Value::Int(*self as i64)
    }
}
impl ToJson for usize {
    fn to_json(&self) -> Value {
        Value::Int(*self as i64)
    }
}
impl ToJson for f64 {
    fn to_json(&self) -> Value {
        Value::Float(*self)
    }
}
impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> Value {
        Value::Arr(self.iter().map(|x| x.to_json()).collect())
    }
}
impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self) -> Value {
        match self {
            Some(v) => v.to_json(),
            None => Value::Null,
        }
    }
}
impl<V: ToJson> ToJson for BTreeMap<String, V> {
    fn to_json(&self) -> Value {
        Value::Obj(self.iter().map(|(k, v)| (k.clone(), v.to_json())).collect())
    }
}

/// Go の json.Marshal（HTML の文字も逃がす。詰めて書く）。
pub fn marshal(v: &Value) -> String {
    let mut s = String::new();
    write(&mut s, v, true, None, 0);
    s
}

/// Go の json.Encoder（SetIndent("", "  ")・SetEscapeHTML(false)）。最後に改行が付く。
pub fn encode_indent(v: &Value) -> String {
    let mut s = String::new();
    write(&mut s, v, false, Some("  "), 0);
    s.push('\n');
    s
}

/// Go の json.MarshalIndent(v, "", "  ")（HTML の文字も逃がす。最後に改行は付かない）。
pub fn marshal_indent(v: &Value) -> String {
    let mut s = String::new();
    write(&mut s, v, true, Some("  "), 0);
    s
}

fn newline(s: &mut String, indent: Option<&str>, depth: usize) {
    if let Some(ind) = indent {
        s.push('\n');
        for _ in 0..depth {
            s.push_str(ind);
        }
    }
}

fn write(s: &mut String, v: &Value, html: bool, indent: Option<&str>, depth: usize) {
    match v {
        Value::Null => s.push_str("null"),
        Value::Bool(b) => s.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => {
            let _ = write!(s, "{i}");
        }
        Value::Float(f) => s.push_str(&format_float(*f)),
        Value::Str(x) => write_str(s, x, html),
        Value::Arr(a) => {
            if a.is_empty() {
                s.push_str("[]");
                return;
            }
            s.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                newline(s, indent, depth + 1);
                write(s, x, html, indent, depth + 1);
            }
            newline(s, indent, depth);
            s.push(']');
        }
        Value::Obj(kv) => {
            if kv.is_empty() {
                s.push_str("{}");
                return;
            }
            s.push('{');
            for (i, (k, x)) in kv.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                newline(s, indent, depth + 1);
                write_str(s, k, html);
                s.push(':');
                if indent.is_some() {
                    s.push(' ');
                }
                write(s, x, html, indent, depth + 1);
            }
            newline(s, indent, depth);
            s.push('}');
        }
    }
}

/// Go の encoding/json の float64 の書き方。
pub fn format_float(f: f64) -> String {
    if f.is_nan() || f.is_infinite() {
        // Go はエラーにする。ここでは null を出す
        return "null".into();
    }
    let a = f.abs();
    if a != 0.0 && !(1e-6..1e21).contains(&a) {
        // 'e' 形式。Go は e-07 を e-7 に整える。正の指数には + を付ける
        let e = format!("{f:e}");
        let (mant, exp) = e.split_once('e').unwrap();
        if let Some(rest) = exp.strip_prefix('-') {
            format!("{mant}e-{rest}")
        } else {
            format!("{mant}e+{exp}")
        }
    } else {
        let s = format!("{f}");
        if s == "-0" { "-0".into() } else { s }
    }
}

fn write_str(s: &mut String, x: &str, html: bool) {
    s.push('"');
    for c in x.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            '<' | '>' | '&' if html => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            '\u{2028}' | '\u{2029}' => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            c if (c as u32) < 0x20 => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            c => s.push(c),
        }
    }
    s.push('"');
}

/// JSON を読む（受領証・go test -json・tsconfig などを読むため）。数値は f64 か i64。
pub fn parse(src: &str) -> Result<Value, String> {
    let mut p = Parser { b: src.as_bytes(), i: 0 };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(format!("{} 文字目の後に余りがあります", p.i));
    }
    Ok(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn err<T>(&self, m: &str) -> Result<T, String> {
        Err(format!("{} 文字目：{m}", self.i))
    }
    fn lit(&mut self, w: &str, v: Value) -> Result<Value, String> {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Ok(v)
        } else {
            self.err("読めない値です")
        }
    }
    fn value(&mut self) -> Result<Value, String> {
        if self.i >= self.b.len() {
            return self.err("値がありません");
        }
        match self.b[self.i] {
            b'n' => self.lit("null", Value::Null),
            b't' => self.lit("true", Value::Bool(true)),
            b'f' => self.lit("false", Value::Bool(false)),
            b'"' => Ok(Value::Str(self.string()?)),
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Value::Arr(a));
                }
                loop {
                    self.ws();
                    a.push(self.value()?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Value::Arr(a));
                        }
                        _ => return self.err("配列が閉じていません"),
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut kv = vec![];
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Value::Obj(kv));
                }
                loop {
                    self.ws();
                    if self.b.get(self.i) != Some(&b'"') {
                        return self.err("キーがありません");
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return self.err(": がありません");
                    }
                    self.i += 1;
                    self.ws();
                    let v = self.value()?;
                    kv.push((k, v));
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Value::Obj(kv));
                        }
                        _ => return self.err("オブジェクトが閉じていません"),
                    }
                }
            }
            _ => self.number(),
        }
    }
    fn number(&mut self) -> Result<Value, String> {
        let st = self.i;
        while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.i += 1;
        }
        let t = std::str::from_utf8(&self.b[st..self.i]).unwrap();
        if t.is_empty() {
            return self.err("読めない値です");
        }
        if let Ok(i) = t.parse::<i64>() {
            return Ok(Value::Int(i));
        }
        t.parse::<f64>().map(Value::Float).or_else(|_| self.err("数値が読めません"))
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let Some(&c) = self.b.get(self.i) else {
                return self.err("文字列が閉じていません");
            };
            match c {
                b'"' => {
                    self.i += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.i += 1;
                    let Some(&e) = self.b.get(self.i) else {
                        return self.err("文字列が閉じていません");
                    };
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                            }
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                        _ => return self.err("読めないエスケープ文字です"),
                    }
                }
                _ => {
                    // UTF-8 の 1 文字を丸ごと写す
                    let st = self.i;
                    self.i += 1;
                    while self.i < self.b.len() && (self.b[self.i] & 0xC0) == 0x80 {
                        self.i += 1;
                    }
                    out.push_str(std::str::from_utf8(&self.b[st..self.i]).unwrap_or("\u{FFFD}"));
                }
            }
        }
    }
    fn hex4(&mut self) -> Result<u32, String> {
        if self.i + 4 > self.b.len() {
            return self.err("\\u の後が短すぎます");
        }
        let t = std::str::from_utf8(&self.b[self.i..self.i + 4]).map_err(|e| e.to_string())?;
        self.i += 4;
        u32::from_str_radix(t, 16).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_like_go() {
        assert_eq!(format_float(1.0), "1");
        assert_eq!(format_float(0.5), "0.5");
        assert_eq!(format_float(1e21), "1e+21");
        assert_eq!(format_float(1.2e-7), "1.2e-7");
        assert_eq!(format_float(0.000001), "0.000001");
        assert_eq!(format_float(123456789.0), "123456789");
    }

    #[test]
    fn escapes_like_go() {
        let v = Value::Arr(vec![Value::str("a<b>&\"\n\u{1}")]);
        let bs = "\\";
        assert_eq!(marshal(&v), format!("[\"a{bs}u003cb{bs}u003e{bs}u0026{bs}\"{bs}n{bs}u0001\"]"));
        assert_eq!(encode_indent(&v), "[\n  \"a<b>&\\\"\\n\\u0001\"\n]\n");
    }

    #[test]
    fn round_trip() {
        let v = parse(r#"{"a": [1, 2.5, "xé"], "b": null, "c": true}"#).unwrap();
        assert_eq!(marshal(&v), r#"{"a":[1,2.5,"xé"],"b":null,"c":true}"#);
    }
}
