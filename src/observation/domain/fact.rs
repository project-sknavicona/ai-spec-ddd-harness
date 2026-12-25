//! 集約 Fact：仕様・コード・AI の目視から分かった、それ以上分けられない 1 つの事実。

use std::fmt;

use super::source_digest::SourceDigest;
use crate::foundation::domain::digest::sha256_hex;
use crate::foundation::domain::json::{JsonValue, ToJson, compact_escaped};

/// 観測事実の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FactKind {
    Component,
    Relation,
    Capability,
    State,
    Effect,
    Authority,
    Contract,
    Convention,
    Translation,
    Runtime,
    Trace,
}

impl FactKind {
    pub const ALL: [FactKind; 11] = [
        FactKind::Component,
        FactKind::Relation,
        FactKind::Capability,
        FactKind::State,
        FactKind::Effect,
        FactKind::Authority,
        FactKind::Contract,
        FactKind::Convention,
        FactKind::Translation,
        FactKind::Runtime,
        FactKind::Trace,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FactKind::Component => "component",
            FactKind::Relation => "relation",
            FactKind::Capability => "capability",
            FactKind::State => "state",
            FactKind::Effect => "effect",
            FactKind::Authority => "authority",
            FactKind::Contract => "contract",
            FactKind::Convention => "convention",
            FactKind::Translation => "translation",
            FactKind::Runtime => "runtime",
            FactKind::Trace => "trace",
        }
    }

    /// 書いてある名前から種類を求める。無い名前なら None。
    pub fn from_name(name: &str) -> Option<FactKind> {
        FactKind::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// 観測事実の出どころ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// 仕様
    Spec,
    /// コード解析
    Telescope,
    /// AI の目視
    Visual,
}

impl Origin {
    pub fn name(self) -> &'static str {
        match self {
            Origin::Spec => "spec",
            Origin::Telescope => "telescope",
            Origin::Visual => "visual",
        }
    }
}

/// 出典の位置（`src/a.rs:3`）。行が分からなければ、ファイルだけを書く。
/// 目視の出典は、AI が書いた文字列のまま持つ。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceLocation(String);

impl SourceLocation {
    pub fn at(file: &str, line: usize) -> SourceLocation {
        SourceLocation(format!("{file}:{line}"))
    }

    /// 書いてある文字列を、そのまま位置とみなす。
    pub fn written(text: &str) -> SourceLocation {
        SourceLocation(text.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// ファイルと行に分ける。最後の `:` の後が整数でなければ、全体をファイルとし、行は 0 にする。
    pub fn split(&self) -> (&str, i64) {
        let line = |text: &str| text.parse::<i64>().ok();
        self.0.rsplit_once(':').and_then(|(file, n)| Some((file, line(n)?))).unwrap_or((&self.0, 0))
    }

    pub fn file(&self) -> &str {
        self.split().0
    }
}

impl fmt::Display for SourceLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 証拠：どこから、何が観測したか（INV-0301-EVIDENCE）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub origin: Origin,
    pub source: SourceLocation,
    /// 出典のファイルのハッシュ値。仕様から作った事実には無い
    pub digest: Option<SourceDigest>,
    /// 観測したもの（`rust-telescope@0.9.19` など。目視は `.sdh/visual/a.ndjson#1` の形）
    pub observer: String,
}

/// 観測事実の ID。証拠の位置は含めないので、行が動いても変わらない（INV-0302-STABLE-ID）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FactId(String);

impl FactId {
    /// 出どころ・種類・観点・主語・述語・値の並びを JSON にし、その sha256 の先頭 16 桁から求める。
    pub fn of(origin: Origin, kind: FactKind, axis: &str, subject: &str, predicate: &str, value: &JsonValue) -> FactId {
        let content = JsonValue::Array(vec![
            JsonValue::str(origin.name()),
            JsonValue::str(kind.name()),
            JsonValue::str(axis),
            JsonValue::str(subject),
            JsonValue::str(predicate),
            value.clone(),
        ]);
        FactId(format!("F-{}", &sha256_hex(compact_escaped(&content).as_bytes())[..16]))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FactId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 観測事実。作った後は変えられないので、ID はいつも中身と一致する。
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    id: FactId,
    kind: FactKind,
    axis: String,
    subject: String,
    predicate: String,
    value: JsonValue,
    evidence: Evidence,
}

impl Fact {
    /// 観測事実を作り、ID を求める。書いた順で ID が変わらないように、value のオブジェクトのキーを並べる。
    pub fn new(kind: FactKind, axis: &str, subject: &str, predicate: &str, value: JsonValue, evidence: Evidence) -> Fact {
        let value = with_sorted_keys(value);
        Fact {
            id: FactId::of(evidence.origin, kind, axis, subject, predicate, &value),
            kind,
            axis: axis.to_string(),
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            value,
            evidence,
        }
    }

    pub fn id(&self) -> &FactId {
        &self.id
    }

    pub fn kind(&self) -> FactKind {
        self.kind
    }

    /// 観点（`context`・`code`・`dependency` など）。
    pub fn axis(&self) -> &str {
        &self.axis
    }

    pub fn subject(&self) -> &str {
        &self.subject
    }

    pub fn predicate(&self) -> &str {
        &self.predicate
    }

    pub fn value(&self) -> &JsonValue {
        &self.value
    }

    /// 値の、文字列の項目。無いか、文字列でなければ空。
    pub fn text(&self, key: &str) -> &str {
        self.value.get(key).and_then(JsonValue::as_str).unwrap_or("")
    }

    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }

    pub fn origin(&self) -> Origin {
        self.evidence.origin
    }

    /// 出典の位置。
    pub fn source(&self) -> &SourceLocation {
        &self.evidence.source
    }

    /// 値だけを変えた観測事実を作る。ID は求め直す。
    pub fn with_value(&self, value: JsonValue) -> Fact {
        Fact::new(self.kind, &self.axis, &self.subject, &self.predicate, value, self.evidence.clone())
    }
}

/// オブジェクトのキーを、入れ子の中まで名前の順に並べる。
fn with_sorted_keys(value: JsonValue) -> JsonValue {
    match value {
        JsonValue::Array(items) => JsonValue::Array(items.into_iter().map(with_sorted_keys).collect()),
        JsonValue::Object(items) => JsonValue::sorted_object(items.into_iter().map(|(key, value)| (key, with_sorted_keys(value)))),
        other => other,
    }
}

/// 観測事実を、種類・主語・述語・ID の順に並べる（INV-0303-SORTED）。
/// ID まで同じもの（出典だけが違うもの）は、元の並びのまま残す。
pub fn sort_facts(facts: &mut [Fact]) {
    facts.sort_by(|a, b| {
        let key = |f: &'_ Fact| f.kind.name();
        key(a).cmp(key(b)).then_with(|| (&a.subject, &a.predicate, &a.id).cmp(&(&b.subject, &b.predicate, &b.id)))
    });
}

impl ToJson for Evidence {
    fn to_json(&self) -> JsonValue {
        let mut items = vec![("origin", JsonValue::str(self.origin.name())), ("source", JsonValue::str(self.source.as_str()))];
        if let Some(digest) = &self.digest {
            items.push(("digest", JsonValue::str(digest.as_str())));
        }
        items.push(("observer", JsonValue::str(&self.observer)));
        JsonValue::object(items)
    }
}

impl ToJson for Fact {
    fn to_json(&self) -> JsonValue {
        JsonValue::object([
            ("id", JsonValue::str(self.id.as_str())),
            ("kind", JsonValue::str(self.kind.name())),
            ("axis", JsonValue::str(&self.axis)),
            ("subject", JsonValue::str(&self.subject)),
            ("predicate", JsonValue::str(&self.predicate)),
            ("content", JsonValue::object([("value", self.value.clone()), ("evidence", self.evidence.to_json())])),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json_map;

    fn fact(subject: &str, source: &str) -> Fact {
        let evidence = Evidence { origin: Origin::Telescope, source: SourceLocation::written(source), digest: None, observer: "t".into() };
        Fact::new(FactKind::Component, "code", subject, "is_unit", json_map! {"name" => "x"}, evidence)
    }

    /// 案件の法則に書ける種類（specification）は、観測事実の種類と同じ。
    #[test]
    fn kinds_match_the_vocabulary() {
        assert_eq!(FactKind::ALL.map(FactKind::name).as_slice(), crate::specification::domain::vocabulary::FACT_KINDS);
    }

    #[test]
    fn same_ids_keep_their_order() {
        let mut facts = vec![fact("b", "z:1"), fact("b", "a:1"), fact("a", "m:1")];
        sort_facts(&mut facts);
        let sources: Vec<&str> = facts.iter().map(|f| f.source().as_str()).collect();
        assert_eq!(sources, ["m:1", "z:1", "a:1"]);
        assert_eq!(facts[1].id(), facts[2].id());
    }

    #[test]
    fn splits_a_location() {
        for (text, want) in [("a.rs:3", ("a.rs", 3)), ("a.rs", ("a.rs", 0)), ("a:b", ("a:b", 0)), ("a:-1", ("a", -1)), ("a:+2", ("a", 2)), ("a:", ("a:", 0))] {
            assert_eq!(SourceLocation::written(text).split(), want, "{text}");
        }
    }

    #[test]
    fn kinds_have_their_own_names() {
        for kind in FactKind::ALL {
            assert_eq!(FactKind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(FactKind::from_name("nope"), None);
    }
}
