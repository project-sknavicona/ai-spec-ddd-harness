//! ファイルごとの約束の JSON。項目の名前と順は、AI とスクリプトが読む約束なので変えない。

use super::contract_text::{event_text, forbidden};
use crate::foundation::domain::json::{JsonValue, ToJson};
use crate::gate::domain::file_contract::{FileContract, TouchingRequirement};
use crate::specification::domain::context_map::Relation;
use crate::specification::domain::model::{Aggregate, Model};

/// コンテキストが決まらないときも、すべての項目を出す（空の文字列と空の配列）。
impl ToJson for FileContract<'_> {
    fn to_json(&self) -> JsonValue {
        let context = self.context.cloned().unwrap_or_default();
        let empty = Model::default();
        let model = self.model.unwrap_or(&empty);
        JsonValue::object([
            ("file", JsonValue::str(&self.file)),
            ("in_field", JsonValue::Bool(self.in_scope)),
            ("context", JsonValue::str(self.context_name())),
            ("layer", JsonValue::str(self.layer())),
            ("context_title", JsonValue::str(context.title)),
            ("role", JsonValue::str(context.role)),
            ("layers", JsonValue::strs(&context.layers)),
            ("upstream", array(self.upstream(), |r| relation(&r.upstream, r))),
            ("downstream", array(self.downstream(), |r| relation(&r.downstream, r))),
            ("laws", array(&self.laws, |(law, forbid)| {
                texts([("id", &law.id), ("title", &law.title), ("forbid", &forbidden(forbid)), ("rationale", &law.rationale)])
            })),
            ("aggregates", array(&model.aggregates, aggregate)),
            ("value_objects", array(&model.value_objects, |v| {
                JsonValue::object([("name", JsonValue::str(&v.name)), ("convention", v.convention.to_json())])
            })),
            ("events", array(&model.events, |e| JsonValue::str(event_text(e)))),
            ("policies", array(&model.policies, |p| item(&p.id, &format!("{}：{}", p.name, p.statement)))),
            ("translations", array(self.translations(), |(r, t)| {
                JsonValue::object([
                    ("id", JsonValue::str(&t.id)),
                    ("relation", JsonValue::str(&r.id)),
                    ("value", JsonValue::str(&t.value)),
                    ("from", t.from.to_json()),
                    ("to", t.to.to_json()),
                ])
            })),
            ("flows", array(&self.flows, |f| {
                JsonValue::object([
                    ("id", JsonValue::str(&f.id)),
                    ("title", JsonValue::str(&f.title)),
                    ("carries", JsonValue::str(&f.carries)),
                    ("end_to_end", array(&f.end_to_end, |e| item(&e.id, &e.statement))),
                ])
            })),
            ("requirements", array(&self.requirements, requirement)),
            ("polestars", array(&self.polestars, |p| item(&p.pattern, &p.path))),
            ("decisions", self.decisions.to_json()),
        ])
    }
}

fn array<T>(items: impl IntoIterator<Item = T>, to_json: impl Fn(T) -> JsonValue) -> JsonValue {
    JsonValue::Array(items.into_iter().map(to_json).collect())
}

/// 値がすべて文字列のオブジェクト。
fn texts<const N: usize>(items: [(&str, &str); N]) -> JsonValue {
    JsonValue::object(items.map(|(key, value)| (key, JsonValue::str(value))))
}

/// ID と文の組。
fn item(id: &str, text: &str) -> JsonValue {
    texts([("id", id), ("text", text)])
}

/// 関係。context は、相手のコンテキストの名前。
fn relation(context: &str, relation: &Relation) -> JsonValue {
    JsonValue::object([
        ("context", JsonValue::str(context)),
        ("relation", JsonValue::str(&relation.id)),
        ("pattern", JsonValue::str(&relation.pattern)),
        ("carries", JsonValue::strs(&relation.carries)),
    ])
}

fn aggregate(aggregate: &Aggregate) -> JsonValue {
    JsonValue::object([
        ("name", JsonValue::str(&aggregate.name)),
        ("states", JsonValue::strs(&aggregate.states)),
        ("invariants", array(&aggregate.invariants, |i| item(&i.id, &i.statement))),
    ])
}

fn requirement(touching: &TouchingRequirement) -> JsonValue {
    let (feature, requirement) = (touching.feature, touching.requirement);
    JsonValue::object([
        ("feature", JsonValue::str(&feature.id)),
        ("feature_title", JsonValue::str(&feature.title)),
        ("id", JsonValue::str(&requirement.id)),
        ("ears", JsonValue::str(&requirement.ears)),
        ("acceptance", array(&touching.acceptance, |(id, then)| item(id.as_str(), then))),
    ])
}
