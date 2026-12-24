//! YAML の木を、Rust の型に読み込む。型の誤りは、行番号の付いた [`TypeError`] として集める。
//!
//! 構造体は [`yaml_fields!`](crate::yaml_fields) で読み込めるようにする。
//!
//! ```
//! #[derive(Default)]
//! struct FileEntry { path: String, size: i64 }
//! sdh::yaml_fields!(FileEntry { path: "path", size: "size" });
//!
//! let e: FileEntry = sdh::foundation::domain::yaml_decode::from_str("path: a\nsize: 3\n").unwrap();
//! assert_eq!((e.path.as_str(), e.size), ("a", 3));
//! ```

use std::collections::BTreeMap;

use super::yaml_node::{self, Kind, Node};
use super::yaml_scalar::{resolve_bool, resolve_float, resolve_int};

/// 値の型の誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeError {
    pub line: usize,
    /// 「line 2: cannot unmarshal !!str `x` into int」の形の文。
    pub message: String,
}

impl TypeError {
    /// 要素 n を型 into として読めない、という誤り。into はメッセージに出す型の名前。
    pub fn new(n: &Node, into: &str) -> TypeError {
        let shown = if n.kind == Kind::Scalar { format!(" `{}`", n.value) } else { String::new() };
        TypeError { line: n.line, message: format!("line {}: cannot unmarshal {}{shown} into {into}", n.line, n.type_name()) }
    }
}

/// YAML の要素から読み込める型。値の無い要素（null）は既定値になる。
pub trait FromNode: Sized + Default {
    /// 読み込む。型が違えば errs に足して、既定値を返す。
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self;
}

/// YAML の文字列を読み込む。中身が無ければ既定値。型の誤りが複数あれば、最初の 1 つの文を返す。
pub fn from_str<T: FromNode>(src: &str) -> Result<T, String> {
    let Some(top) = yaml_node::parse(src)? else {
        return Ok(T::default());
    };
    let mut errs = vec![];
    let v = T::from_node(&top, &mut errs);
    match errs.into_iter().next() {
        Some(e) => Err(e.message),
        None => Ok(v),
    }
}

/// 表の項目 1 つを読み込む。項目が無ければ既定値。
pub fn field<T: FromNode>(n: &Node, key: &str, errs: &mut Vec<TypeError>) -> T {
    n.get(key).map_or_else(T::default, |v| T::from_node(v, errs))
}

/// 構造体に [`FromNode`] を実装する。左が構造体の項目、右が YAML のキー。すべての項目を書く。
///
/// 誤りの文には構造体の名前が出る。別の名前を出すときは `yaml_fields!(Signoff as "Record" { … })` と書く。
#[macro_export]
macro_rules! yaml_fields {
    ($name:ident { $($body:tt)* }) => {
        $crate::yaml_fields!(@impl $name, stringify!($name), { $($body)* });
    };
    ($name:ident as $shown:literal { $($body:tt)* }) => {
        $crate::yaml_fields!(@impl $name, $shown, { $($body)* });
    };
    (@impl $name:ident, $shown:expr, { $($field:ident : $key:expr),* $(,)? }) => {
        impl $crate::foundation::domain::yaml_decode::FromNode for $name {
            fn from_node(
                n: &$crate::foundation::domain::yaml_node::Node,
                errs: &mut Vec<$crate::foundation::domain::yaml_decode::TypeError>,
            ) -> Self {
                if n.kind == $crate::foundation::domain::yaml_node::Kind::Map {
                    return $name { $($field: $crate::foundation::domain::yaml_decode::field(n, $key, errs)),* };
                }
                if !n.is_null() {
                    errs.push($crate::foundation::domain::yaml_decode::TypeError {
                        line: n.line,
                        message: format!("line {}: cannot unmarshal into {}", n.line, $shown),
                    });
                }
                Self::default()
            }
        }
    };
}

/// 型が違うときの共通の扱い：null は既定値にし、ほかは誤りに足す。
fn mismatch<T: Default>(n: &Node, into: &str, errs: &mut Vec<TypeError>) -> T {
    if !n.is_null() {
        errs.push(TypeError::new(n, into));
    }
    T::default()
}

/// 引用符の無いスカラーの値。数と真偽値は、引用符があれば文字列なので読まない。
fn plain_value(n: &Node) -> Option<&str> {
    (n.kind == Kind::Scalar && n.plain && !n.is_null()).then_some(n.value.as_str())
}

impl FromNode for String {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if n.kind == Kind::Scalar && !n.is_null() { n.value.clone() } else { mismatch(n, "string", errs) }
    }
}

macro_rules! integer_from_node {
    ($t:ty, $shown:expr) => {
        impl FromNode for $t {
            fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
                let Some(s) = plain_value(n) else { return mismatch(n, $shown, errs) };
                if let Some(v) = resolve_int(s).and_then(|v| <$t>::try_from(v).ok()) {
                    return v;
                }
                // 1.0 のように、整数で表せる小数も受け付ける
                match resolve_float(s) {
                    Some(f) if f.is_finite() && f.fract() == 0.0 => f as $t,
                    _ => mismatch(n, $shown, errs),
                }
            }
        }
    };
}
integer_from_node!(i64, "int64");
integer_from_node!(i32, "int");
integer_from_node!(usize, "uint");

impl FromNode for f64 {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        let v = plain_value(n).and_then(|s| resolve_int(s).map(|i| i as f64).or_else(|| resolve_float(s)));
        v.unwrap_or_else(|| mismatch(n, "float64", errs))
    }
}

impl FromNode for bool {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        plain_value(n).and_then(resolve_bool).unwrap_or_else(|| mismatch(n, "bool", errs))
    }
}

impl<T: FromNode> FromNode for Vec<T> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        match n.kind {
            Kind::Seq => n.content.iter().map(|c| T::from_node(c, errs)).collect(),
            _ => mismatch(n, "[]T", errs),
        }
    }
}

impl<V: FromNode> FromNode for BTreeMap<String, V> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        match n.kind {
            Kind::Map => n.pairs().map(|(k, v)| (k.value.clone(), V::from_node(v, errs))).collect(),
            _ => mismatch(n, "map[string]T", errs),
        }
    }
}

impl<T: FromNode> FromNode for Option<T> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        (!n.is_null()).then(|| T::from_node(n, errs))
    }
}

impl<T: FromNode> FromNode for Box<T> {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        Box::new(T::from_node(n, errs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default, Debug, PartialEq)]
    struct Item {
        name: String,
        n: i32,
    }
    yaml_fields!(Item { name: "name", n: "n" });

    #[derive(Default, Debug)]
    struct Renamed {
        items: Vec<Item>,
        extra: Option<Box<Item>>,
        table: BTreeMap<String, bool>,
    }
    yaml_fields!(Renamed as "Record" { items: "items", extra: "extra", table: "table" });

    #[test]
    fn collects_every_type_error_with_its_line() {
        let top = yaml_node::parse("items:\n  - { name: [a], n: x }\n  - 3\ntable: [1]\n").unwrap().unwrap();
        let mut errs = vec![];
        let r = Renamed::from_node(&top, &mut errs);
        assert_eq!(r.items.len(), 2);
        let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(
            messages,
            [
                "line 2: cannot unmarshal !!seq into string",
                "line 2: cannot unmarshal !!str `x` into int",
                "line 3: cannot unmarshal into Item",
                "line 4: cannot unmarshal !!seq into map[string]T",
            ]
        );
    }

    #[test]
    fn shown_name_and_missing_values() {
        assert_eq!(from_str::<Renamed>("- a\n").unwrap_err(), "line 1: cannot unmarshal into Record");
        let r: Renamed = from_str("items:\nextra: { name: a, n: 2.0 }\ntable: { x: true }\n").unwrap();
        assert!(r.items.is_empty());
        assert_eq!(r.extra, Some(Box::new(Item { name: "a".into(), n: 2 })));
        assert!(r.table["x"]);
        assert!(from_str::<Renamed>("").unwrap().extra.is_none());
    }
}
