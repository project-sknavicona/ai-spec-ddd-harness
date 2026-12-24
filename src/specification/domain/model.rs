//! spec/contexts/<コンテキスト>/model.yaml：集約・値オブジェクト・イベント・方針。

use std::collections::BTreeMap;

use super::context_map::Basis;

/// model.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub format: String,
    pub context: String,
    pub value_objects: Vec<ValueObject>,
    pub aggregates: Vec<Aggregate>,
    pub events: Vec<Event>,
    pub policies: Vec<Policy>,
}

spec_form!(Model "model" {
    format: Required, context: Required, value_objects: Optional, aggregates: Optional, events: Optional, policies: Optional,
});

/// 値オブジェクトと、値の決まり。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValueObject {
    pub name: String,
    pub convention: BTreeMap<String, String>,
}

spec_form!(ValueObject "value_object" { name: Required, convention: Optional });

/// 集約。`states` の最初が、始めの状態。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aggregate {
    pub name: String,
    pub root: String,
    pub states: Vec<String>,
    pub terminal: Vec<String>,
    pub invariants: Vec<Invariant>,
    pub commands: Vec<Command>,
}

spec_form!(Aggregate "aggregate" {
    name: Required, root: Optional, states: Optional, terminal: Optional, invariants: Optional, commands: Optional,
});

/// 不変条件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Invariant {
    pub id: String,
    pub statement: String,
    pub rationale: String,
    pub basis: Vec<Basis>,
}

spec_form!(Invariant "invariant" { id: Required, statement: Required, rationale: Rationale, basis: Optional });

/// 集約の操作。`from` と `to` があれば、状態の遷移。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Command {
    pub name: String,
    pub emits: Vec<String>,
    pub from: Vec<String>,
    pub to: String,
}

spec_form!(Command "command" { name: Required, emits: Optional, from: Optional, to: Optional });

/// イベント。`published` なら、ほかの案件が使う。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Event {
    pub name: String,
    pub version: i32,
    pub published: bool,
    pub fields: Vec<EventField>,
}

spec_form!(Event "event" { name: Required, version: Optional, published: Optional, fields: Optional });

/// イベントの項目。外部の操作の項目（`uses.fields`）も同じ形。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventField {
    pub name: String,
    pub r#type: String,
}

spec_form!(EventField "eventfield" { name: Required, r#type as "type": Required });

/// 方針。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Policy {
    pub id: String,
    pub name: String,
    pub statement: String,
    pub order: Option<PolicyOrder>,
    pub rationale: String,
    pub basis: Vec<Basis>,
}

spec_form!(Policy "policy" { id: Required, name: Required, statement: Required, order: Optional, rationale: Rationale, basis: Optional });

/// 方針の順序：`before` の前、`after` の後。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PolicyOrder {
    pub before: Vec<String>,
    pub after: Vec<String>,
}

spec_form!(PolicyOrder "policyorder" { before: Optional, after: Optional });

impl Model {
    /// 名前の集約・値オブジェクト・イベントがあるか。
    pub fn has_named(&self, name: &str) -> bool {
        self.aggregates.iter().any(|x| x.name == name) || self.value_objects.iter().any(|x| x.name == name) || self.events.iter().any(|x| x.name == name)
    }
}
