//! JSON の値と書き出し。項目の順・数・文字・インデントを、0.9.19 と同じバイト列にする（POL-0102-SAME-BYTES）。
//!
//! | 関数 | 形 | `<` `>` `&` | 最後の改行 | 使う所 |
//! |---|---|---|---|---|
//! | [`compact_escaped`] | 1 行 | `\u003c` などにする | 無し | 観測事実の ID の計算、フックの記録 |
//! | [`compact`] | 1 行 | そのまま | 無し | テスト。`sdh observe` とフックの標準出力は、[`compact_escaped`] の結果を置き換えて、値に `\\u003c` などの文字が無ければこれと同じ形にする |
//! | [`pretty`] | 空白 2 つのインデント | そのまま | 1 つ | `--format json`・`sarif`、公開するイベントのハッシュ値 |
//! | [`pretty_escaped`] | 空白 2 つのインデント | `\u003c` などにする | 無し | 受領証のファイル（改行は書く側が足す） |

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// JSON の値。
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<JsonValue>),
    /// 項目は、入れた順に書く。
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// 文字列の値。
    pub fn str(s: impl Into<String>) -> JsonValue {
        JsonValue::Str(s.into())
    }

    /// 文字列の配列。
    pub fn strs<S: AsRef<str>>(items: &[S]) -> JsonValue {
        JsonValue::Array(items.iter().map(|x| JsonValue::str(x.as_ref())).collect())
    }

    /// 項目を渡した順のまま書くオブジェクト。
    pub fn object<K: Into<String>>(items: impl IntoIterator<Item = (K, JsonValue)>) -> JsonValue {
        JsonValue::Object(items.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// キーを並べ替えて書くオブジェクト。同じキーは、後のものを使う。
    pub fn sorted_object<K: Into<String>>(items: impl IntoIterator<Item = (K, JsonValue)>) -> JsonValue {
        let sorted: BTreeMap<String, JsonValue> = items.into_iter().map(|(k, v)| (k.into(), v)).collect();
        JsonValue::Object(sorted.into_iter().collect())
    }

    /// オブジェクトの項目を引く。同じキーが 2 つあれば、先のものを返す。
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s),
            _ => None,
        }
    }

    /// 数の値。整数も小数として返す。
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            JsonValue::Int(i) => Some(*i as f64),
            JsonValue::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(items) => Some(items),
            _ => None,
        }
    }
}

/// JSON の値に変えられる型。
pub trait ToJson {
    fn to_json(&self) -> JsonValue;
}

/// キーを並べ替えて書くオブジェクトを作る。値は [`ToJson`] の型なら何でもよい。
/// `json_map! {"name" => name, "line" => 3usize}`
#[macro_export]
macro_rules! json_map {
    ($($key:expr => $value:expr),* $(,)?) => {
        $crate::foundation::domain::json::JsonValue::sorted_object([
            $(($key.to_string(), $crate::foundation::domain::json::ToJson::to_json(&$value))),*
        ] as [(String, $crate::foundation::domain::json::JsonValue); _])
    };
}

impl ToJson for JsonValue {
    fn to_json(&self) -> JsonValue {
        self.clone()
    }
}

impl ToJson for String {
    fn to_json(&self) -> JsonValue {
        JsonValue::str(self)
    }
}

impl ToJson for &str {
    fn to_json(&self) -> JsonValue {
        JsonValue::str(*self)
    }
}

impl ToJson for bool {
    fn to_json(&self) -> JsonValue {
        JsonValue::Bool(*self)
    }
}

impl ToJson for i64 {
    fn to_json(&self) -> JsonValue {
        JsonValue::Int(*self)
    }
}

impl ToJson for i32 {
    fn to_json(&self) -> JsonValue {
        JsonValue::Int(i64::from(*self))
    }
}

impl ToJson for usize {
    fn to_json(&self) -> JsonValue {
        JsonValue::Int(*self as i64)
    }
}

impl ToJson for f64 {
    fn to_json(&self) -> JsonValue {
        JsonValue::Float(*self)
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> JsonValue {
        JsonValue::Array(self.iter().map(ToJson::to_json).collect())
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self) -> JsonValue {
        self.as_ref().map_or(JsonValue::Null, ToJson::to_json)
    }
}

impl<V: ToJson> ToJson for BTreeMap<String, V> {
    fn to_json(&self) -> JsonValue {
        JsonValue::object(self.iter().map(|(k, v)| (k.as_str(), v.to_json())))
    }
}

/// 1 行に書く。`<` `>` `&` は `\u003c` の形にする。
pub fn compact_escaped(v: &JsonValue) -> String {
    render(v, true, false)
}

/// 1 行に書く。`<` `>` `&` はそのまま書く。
pub fn compact(v: &JsonValue) -> String {
    render(v, false, false)
}

/// 空白 2 つのインデントで書き、最後に改行を 1 つ付ける。`<` `>` `&` はそのまま書く。
pub fn pretty(v: &JsonValue) -> String {
    render(v, false, true) + "\n"
}

/// 空白 2 つのインデントで書く。最後に改行は付けない。`<` `>` `&` は `\u003c` の形にする。
pub fn pretty_escaped(v: &JsonValue) -> String {
    render(v, true, true)
}

fn render(v: &JsonValue, escape_html: bool, indent: bool) -> String {
    let mut w = Writer { out: String::new(), escape_html, indent, depth: 0 };
    w.value(v);
    w.out
}

struct Writer {
    out: String,
    escape_html: bool,
    indent: bool,
    depth: usize,
}

impl Writer {
    fn value(&mut self, v: &JsonValue) {
        match v {
            JsonValue::Null => self.out.push_str("null"),
            JsonValue::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            JsonValue::Int(i) => self.out.push_str(&i.to_string()),
            JsonValue::Float(f) => self.out.push_str(&format_float(*f)),
            JsonValue::Str(s) => self.string(s),
            JsonValue::Array(items) => self.block('[', ']', items, |w, x| w.value(x)),
            JsonValue::Object(items) => self.block('{', '}', items, |w, (key, x)| {
                w.string(key);
                w.out.push_str(if w.indent { ": " } else { ":" });
                w.value(x);
            }),
        }
    }

    /// かっこの中に、要素をコンマで区切って書く。空なら、かっこだけを書く。
    fn block<T>(&mut self, open: char, close: char, items: &[T], write_item: impl Fn(&mut Writer, &T)) {
        self.out.push(open);
        if !items.is_empty() {
            self.depth += 1;
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    self.out.push(',');
                }
                self.new_line();
                write_item(self, x);
            }
            self.depth -= 1;
            self.new_line();
        }
        self.out.push(close);
    }

    fn new_line(&mut self) {
        if self.indent {
            self.out.push('\n');
            self.out.push_str(&"  ".repeat(self.depth));
        }
    }

    fn string(&mut self, s: &str) {
        self.out.push('"');
        for c in s.chars() {
            match c {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\t' => self.out.push_str("\\t"),
                '\0'..='\u{1f}' | '\u{2028}' | '\u{2029}' => self.code_point(c),
                '<' | '>' | '&' if self.escape_html => self.code_point(c),
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    fn code_point(&mut self, c: char) {
        let _ = write!(self.out, "\\u{:04x}", u32::from(c));
    }
}

/// 小数の書き方。整数の値には小数点を付けず、0.000001 未満と 1e21 以上は指数で書く。
/// 数でない値と無限大は、JSON に書けないので null にする。
pub fn format_float(f: f64) -> String {
    if !f.is_finite() {
        return "null".into();
    }
    if f == 0.0 || (1e-6..1e21).contains(&f.abs()) {
        return f.to_string();
    }
    let s = format!("{f:e}");
    // 正の指数には + を付ける（1e+21）
    if s.contains("e-") { s } else { s.replace('e', "e+") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_map_sorts_keys_and_accepts_mixed_types() {
        let v = json_map! {"z" => 1usize, "a" => "x", "m" => vec![true], "n" => None::<String>};
        assert_eq!(compact(&v), r#"{"a":"x","m":[true],"n":null,"z":1}"#);
        assert_eq!(compact(&json_map! {}), "{}");
    }

    #[test]
    fn floats_that_json_cannot_hold_become_null() {
        assert_eq!(format_float(f64::NAN), "null");
        assert_eq!(format_float(f64::NEG_INFINITY), "null");
        assert_eq!(format_float(-1.5e300), "-1.5e+300");
    }
}
