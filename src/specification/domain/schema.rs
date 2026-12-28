//! 形の検査：YAML の木を型と照らして、形式に無い項目・必須の項目の抜け・理由の抜けを調べる。
//! 値の型の誤りは、この後の読み込み（`FromNode`）が見つける。
//!
//! 仕様の構造体は、宣言のすぐ後の `spec_form!` で、読み込みと形の検査を付ける。

use std::collections::BTreeMap;

use super::position::{LAW_RATIONALE, LAW_SCHEMA, Position, Positions, Problem};
use crate::foundation::domain::text::quote;
use crate::foundation::domain::yaml_decode::TypeError;
use crate::foundation::domain::yaml_node::{Kind, Node};

/// この版の sdh が読める形式の版。
pub const FORMAT_VERSION: &str = "1";

/// 項目が無いときの扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// 無くてよい
    Optional,
    /// 必ず要る（無ければ SPEC-SCHEMA）
    Required,
    /// 必ず要る一覧（無ければ SPEC-SCHEMA）。空の一覧は、参照の検査が別の文で示す
    Listed,
    /// 理由として要る（無ければ SPEC-RATIONALE）
    Rationale,
}

/// 形の検査ができる型。
pub trait Form {
    /// 要素 n の形を調べる。path は、ファイルの先頭から要素までの経路。
    fn check(n: &Node, path: &str, checker: &mut FormChecker);
}

macro_rules! leaf_form {
    ($($t:ty),*) => {$(
        impl Form for $t {
            fn check(n: &Node, path: &str, checker: &mut FormChecker) {
                checker.accepts(n, path);
            }
        }
    )*};
}
leaf_form!(String, i32, i64, f64, bool);

impl<V> Form for BTreeMap<String, V> {
    fn check(n: &Node, path: &str, checker: &mut FormChecker) {
        checker.accepts(n, path);
    }
}

impl<T: Form> Form for Vec<T> {
    fn check(n: &Node, path: &str, checker: &mut FormChecker) {
        if checker.accepts(n, path) && n.kind == Kind::Seq {
            for (i, item) in n.content.iter().enumerate() {
                T::check(item, &format!("{path}[{i}]"), checker);
            }
        }
    }
}

impl<T: Form> Form for Option<T> {
    fn check(n: &Node, path: &str, checker: &mut FormChecker) {
        T::check(n, path, checker);
    }
}

/// 構造体の場所に、組でない値を書いたときの誤り。1 つの値は、数や真偽値でも !!str と書く。
pub fn struct_type_error(n: &Node, shown: &str) -> TypeError {
    let written = if n.kind == Kind::Scalar { "!!str" } else { n.type_name() };
    TypeError { line: n.line, message: format!("line {}: cannot unmarshal {written} into spec.{shown}", n.line) }
}

/// 構造体の項目 1 つの決まり：名前・要るかどうか・子の調べ方。
pub type FieldForm = (&'static str, Need, fn(&Node, &str, &mut FormChecker));

/// 1 つのファイルの形を調べ、誤りと、ID・名前の位置を集める。
pub struct FormChecker<'a> {
    file: &'a str,
    problems: &'a mut Vec<Problem>,
    positions: &'a mut Positions,
}

impl<'a> FormChecker<'a> {
    pub fn new(file: &'a str, problems: &'a mut Vec<Problem>, positions: &'a mut Positions) -> FormChecker<'a> {
        FormChecker { file, problems, positions }
    }

    fn add(&mut self, law: &'static str, line: usize, message: String) {
        self.problems.push(Problem { law, at: Position::new(self.file, line), message, is_missing_value_object: false });
    }

    /// 別名（*）なら誤りにして false を返す。
    pub fn accepts(&mut self, n: &Node, path: &str) -> bool {
        if n.kind == Kind::Alias {
            self.add(LAW_SCHEMA, n.line, format!("{}：YAML の別名（*）は使えません", shown_path(path)));
        }
        n.kind != Kind::Alias
    }

    /// 構造体の形を調べる。kind は、名前の位置を記録するときの種類。
    pub fn check_struct(&mut self, n: &Node, path: &str, kind: &str, fields: &[FieldForm]) {
        if !self.accepts(n, path) || n.kind != Kind::Map {
            return;
        }
        let mut present: BTreeMap<&str, &Node> = BTreeMap::new();
        for (key, value) in n.pairs() {
            let Some((name, _, check)) = fields.iter().find(|(name, ..)| *name == key.value) else {
                self.add(LAW_SCHEMA, key.line, format!("{}：不明な項目 {} があります", shown_path(path), quote(&key.value)));
                continue;
            };
            if present.insert(name, value).is_some() {
                self.add(LAW_SCHEMA, key.line, format!("{}：項目 {} が 2 回あります", shown_path(path), quote(&key.value)));
            }
            let child_path = if path.is_empty() { (*name).to_string() } else { format!("{path}.{name}") };
            check(value, &child_path, self);
        }
        for (name, need, _) in fields {
            let empty_list = |v: &Node| *need == Need::Listed && v.kind == Kind::Seq;
            if present.get(name).is_some_and(|v| !is_empty(v) || empty_list(v)) {
                continue;
            }
            match need {
                Need::Optional => {}
                Need::Required | Need::Listed => self.add(LAW_SCHEMA, n.line, format!("{}：必須の項目 {} がありません", shown_path(path), quote(name))),
                Need::Rationale => self.add(LAW_RATIONALE, n.line, format!("{}：理由（{name}）がありません", shown_path(path))),
            }
        }
        let written = |name: &str| present.get(name).filter(|v| v.kind == Kind::Scalar && !v.value.is_empty()).copied();
        if let Some(id) = written("id") {
            self.positions.add_id(&id.value, Position::new(self.file, id.line));
        }
        if let Some(name) = written("name") {
            self.positions.add_name(kind, &name.value, Position::new(self.file, name.line));
        }
    }

    /// ファイルの一番上が組で、format が `sdh/<種類>@<版>` かを調べる。
    pub fn check_format(&mut self, top: &Node, kind: &str) {
        if top.kind != Kind::Map {
            self.add(LAW_SCHEMA, top.line, "ファイルの中身は、キーと値の組（マッピング）でなければなりません".into());
            return;
        }
        let Some(format) = top.get("format") else { return };
        let want = format!("sdh/{kind}@{FORMAT_VERSION}");
        if format.value == want {
            return;
        }
        let (written, want_shown) = (quote(&format.value), quote(&want));
        let message = if format.value.starts_with(&format!("sdh/{kind}@")) {
            format!("形式の版 {written} は、この版の sdh コマンドでは読めません（読めるのは {want_shown}）。`sdh migrate` で移します")
        } else {
            format!("format は {want_shown} でなければなりません（今は {written}）")
        };
        self.add(LAW_SCHEMA, format.line, message);
    }
}

fn is_empty(v: &Node) -> bool {
    match v.kind {
        Kind::Scalar => v.is_null() || v.value.trim().is_empty(),
        Kind::Seq | Kind::Map => v.content.is_empty(),
        Kind::Alias => false,
    }
}

fn shown_path(path: &str) -> &str {
    if path.is_empty() { "ファイルの先頭" } else { path }
}

/// 項目の子の調べ方。項目の型は、値の取り出し方から決まる。
pub fn form_of<S, T: Form>(_: fn(&S) -> &T) -> fn(&Node, &str, &mut FormChecker) {
    T::check
}

/// 仕様の構造体に、読み込みと形の検査を付ける。構造体は普通に宣言し、その全部の項目を、宣言した順にここにも書く。
/// 構造体の名前の後は、名前の位置を記録するときの種類。項目は `名前: 要るかどうか` と書き、YAML のキーが違えば `名前 as "キー"` とする。
macro_rules! spec_form {
    ($name:ident $kind:literal { $($field:ident $(as $key:literal)? : $need:ident),* $(,)? }) => {
        impl $crate::foundation::domain::yaml_decode::FromNode for $name {
            fn from_node(
                n: &$crate::foundation::domain::yaml_node::Node,
                errs: &mut Vec<$crate::foundation::domain::yaml_decode::TypeError>,
            ) -> Self {
                if n.kind == $crate::foundation::domain::yaml_node::Kind::Map {
                    return $name {
                        $($field: $crate::foundation::domain::yaml_decode::field(n, [$($key,)? stringify!($field)][0], errs)),*
                    };
                }
                if !n.is_null() {
                    errs.push($crate::specification::domain::schema::struct_type_error(n, stringify!($name)));
                }
                Self::default()
            }
        }

        impl $crate::specification::domain::schema::Form for $name {
            fn check(
                n: &$crate::foundation::domain::yaml_node::Node,
                path: &str,
                checker: &mut $crate::specification::domain::schema::FormChecker,
            ) {
                use $crate::specification::domain::schema::{Need, form_of};
                checker.check_struct(n, path, $kind, &[$(([$($key,)? stringify!($field)][0], Need::$need, form_of(|v: &$name| &v.$field))),*]);
            }
        }
    };
}
