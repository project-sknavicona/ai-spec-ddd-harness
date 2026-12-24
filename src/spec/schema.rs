//! 形の検査：YAML の木を型と照らして、知らないキー・必須の項目・理由の抜けを調べる。
//! 値の型の誤りは、この後の読み込み（FromNode）が見つける。

use std::collections::BTreeMap;

use super::load::Loader;
use crate::util::q;
use crate::yaml::{Kind, Node};

/// この版の sdh コマンドが読める形式の版。
pub const FORMAT_VERSION: &str = "1";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Req {
    None,
    Required,
    Rationale,
}

/// 形の検査ができる型。
pub trait Schema {
    fn walk(n: &Node, path: &str, w: &mut Walker);
}

macro_rules! leaf_schema {
    ($($t:ty),*) => {$(
        impl Schema for $t {
            fn walk(n: &Node, path: &str, w: &mut Walker) {
                w.alias(n, path);
            }
        }
    )*};
}
leaf_schema!(String, i32, i64, f64, bool);

impl<V> Schema for BTreeMap<String, V> {
    fn walk(n: &Node, path: &str, w: &mut Walker) {
        w.alias(n, path);
    }
}

impl<T: Schema> Schema for Vec<T> {
    fn walk(n: &Node, path: &str, w: &mut Walker) {
        if !w.alias(n, path) || n.kind != Kind::Seq {
            return;
        }
        for (i, c) in n.content.iter().enumerate() {
            T::walk(c, &format!("{path}[{i}]"), w);
        }
    }
}

impl<T: Schema> Schema for Option<T> {
    fn walk(n: &Node, path: &str, w: &mut Walker) {
        T::walk(n, path, w)
    }
}

/// Go の型の名前（読み込みのエラーの文面用）。
pub fn tag_of(n: &Node) -> &'static str {
    match n.kind {
        Kind::Seq => "!!seq",
        Kind::Map => "!!map",
        Kind::Alias => "!!alias",
        Kind::Scalar => "!!str",
    }
}

pub struct Walker<'a> {
    pub(super) l: &'a mut Loader,
    pub(super) file: String,
}

impl Walker<'_> {
    /// 別名（*）なら問題にして false を返す。
    pub fn alias(&mut self, n: &Node, path: &str) -> bool {
        if n.kind == Kind::Alias {
            self.l.add("SPEC-SCHEMA", &self.file, n.line, format!("{}：YAML の別名（*）は使えません", label(path)));
            return false;
        }
        true
    }

    pub fn walk_struct(
        &mut self,
        n: &Node,
        path: &str,
        fields: &[(&str, Req)],
        kind: &str,
        child: &dyn Fn(&str, &Node, &str, &mut Walker),
    ) {
        let mut present: Vec<(&str, &Node)> = vec![];
        for (k, v) in n.pairs() {
            let Some((key, _)) = fields.iter().find(|(key, _)| *key == k.value) else {
                self.l.add("SPEC-SCHEMA", &self.file, k.line, format!("{}：不明な項目 {} があります", label(path), q(&k.value)));
                continue;
            };
            if present.iter().any(|(p, _)| p == key) {
                self.l.add("SPEC-SCHEMA", &self.file, k.line, format!("{}：項目 {} が 2 回あります", label(path), q(&k.value)));
                // Go と同じく、後の値で上書きする
                present.retain(|(p, _)| p != key);
            }
            present.push((key, v));
            child(key, v, &join(path, key), self);
        }

        for (key, req) in fields {
            let v = present.iter().find(|(p, _)| p == key).map(|(_, v)| *v);
            let empty = v.is_none_or(is_empty);
            match req {
                Req::Required if empty => {
                    self.l.add("SPEC-SCHEMA", &self.file, n.line, format!("{}：必須の項目 {} がありません", label(path), q(key)));
                }
                Req::Rationale if empty => {
                    self.l.add("SPEC-RATIONALE", &self.file, n.line, format!("{}：理由（{key}）がありません", label(path)));
                }
                _ => {}
            }
        }

        self.record(&present, kind);
    }

    /// ID と名前の位置を覚える。
    fn record(&mut self, present: &[(&str, &Node)], kind: &str) {
        let get = |k: &str| present.iter().find(|(p, _)| *p == k).map(|(_, v)| *v);
        if let Some(v) = get("id")
            && v.kind == Kind::Scalar
            && !v.value.is_empty()
        {
            let p = super::Pos { file: self.file.clone(), line: v.line };
            self.l.id_all.entry(v.value.clone()).or_default().push(p.clone());
            self.l.id_pos.entry(v.value.clone()).or_insert(p);
        }
        if let Some(v) = get("name")
            && v.kind == Kind::Scalar
            && !v.value.is_empty()
        {
            let key = format!("{kind}:{}", v.value);
            let p = super::Pos { file: self.file.clone(), line: v.line };
            self.l.name_pos.entry(key.clone()).or_insert(p.clone());
            // 同じ名前が複数のファイル（コンテキスト）にあり得るので、ファイルごとの位置も覚える
            self.l.name_pos.insert(format!("{key}@{}", self.file), p);
        }
    }

    /// 先頭の format が sdh/<kind>@<版> かを確かめる。
    pub fn check_format(&mut self, top: &Node, kind: &str) {
        if top.kind != Kind::Map {
            self.l.add("SPEC-SCHEMA", &self.file, top.line, "ファイルの中身は、キーと値の組（マッピング）でなければなりません".into());
            return;
        }
        for (k, v) in top.pairs() {
            if k.value != "format" {
                continue;
            }
            let want = format!("sdh/{kind}@{FORMAT_VERSION}");
            if v.value == want {
            } else if v.value.starts_with(&format!("sdh/{kind}@")) {
                self.l.add(
                    "SPEC-SCHEMA",
                    &self.file,
                    v.line,
                    format!("形式の版 {} は、この版の sdh コマンドでは読めません（読めるのは {}）。`sdh migrate` で移します", q(&v.value), q(&want)),
                );
            } else {
                self.l.add("SPEC-SCHEMA", &self.file, v.line, format!("format は {} でなければなりません（今は {}）", q(&want), q(&v.value)));
            }
            return;
        }
    }
}

fn is_empty(v: &Node) -> bool {
    match v.kind {
        Kind::Scalar => v.is_null() || v.value.trim().is_empty(),
        Kind::Seq | Kind::Map => v.content.is_empty(),
        Kind::Alias => false,
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{path}.{key}") }
}

fn label(path: &str) -> &str {
    if path.is_empty() { "ファイルの先頭" } else { path }
}
