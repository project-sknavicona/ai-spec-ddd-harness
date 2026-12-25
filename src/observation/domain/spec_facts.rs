//! 仕様から観測事実を作る。述語の一覧は spec/detail/FEAT-0003-OBSERVE.md にある。

use std::collections::BTreeMap;

use super::fact::{Evidence, Fact, FactKind, Origin, SourceLocation, sort_facts};
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::yaml_node::{Kind, Node};
use crate::json_map;
use crate::specification::domain::context_map::{Context, Relation};
use crate::specification::domain::document::Document;
use crate::specification::domain::feature::Feature;
use crate::specification::domain::flow::Flow;
use crate::specification::domain::model::{Aggregate, Command, Event, Model, Policy};
use crate::specification::domain::position::Position;
use crate::specification::domain::spec::Spec;

/// 仕様の宣言を、出どころが spec の観測事実にする。並べ替えて返す。
pub fn facts_from_spec(spec: &Spec, tool_version: &str) -> Vec<Fact> {
    let mut b = SpecFacts { spec, observer: format!("sdh-spec@{tool_version}"), facts: vec![] };
    b.context_map();
    spec.models.iter().for_each(|m| b.model(m));
    spec.flows.iter().for_each(|f| b.flow(f));
    spec.features.iter().for_each(|f| b.feature(f));
    sort_facts(&mut b.facts);
    b.facts
}

struct SpecFacts<'a> {
    spec: &'a Spec,
    observer: String,
    facts: Vec<Fact>,
}

impl SpecFacts<'_> {
    fn add(&mut self, (kind, axis): (FactKind, &str), subject: &str, predicate: &str, value: JsonValue, at: &Position) {
        let evidence =
            Evidence { origin: Origin::Spec, source: SourceLocation::written(&at.to_string()), digest: None, observer: self.observer.clone() };
        self.facts.push(Fact::new(kind, axis, subject, predicate, value, evidence));
    }

    fn context_map(&mut self) {
        let Some(map) = &self.spec.context_map else { return };
        for context in &map.value.contexts {
            self.context(context, &map.path);
        }
        let tree = map.tree();
        let nodes = item(tree.as_ref(), "relations");
        for (i, relation) in map.value.relations.iter().enumerate() {
            self.relation(relation, nth(nodes, i), &map.path);
        }
    }

    fn context(&mut self, context: &Context, path: &str) {
        let mut items = vec![("context", JsonValue::str(&context.name)), ("status", JsonValue::str(&context.status))];
        if !context.role.is_empty() {
            items.push(("role", JsonValue::str(&context.role)));
        }
        if !context.layers.is_empty() {
            items.push(("layers", JsonValue::strs(&context.layers)));
        }
        let at = self.spec.position_of_name("context", &context.name, path);
        self.add((FactKind::Component, "context"), &context.name, "is_context", JsonValue::sorted_object(items), &at);
    }

    fn relation(&mut self, relation: &Relation, node: Option<&Node>, path: &str) {
        let value = json_map! {
            "target" => relation.upstream,
            "relation" => relation.id,
            "pattern" => relation.pattern,
            "carries" => list_or_null(&relation.carries, item(node, "carries")),
            "from_context" => relation.downstream,
            "to_context" => relation.upstream,
        };
        let at = self.spec.position_of_id(&relation.id, path);
        self.add((FactKind::Relation, "context"), &relation.downstream, "depends_on", value, &at);
        for (i, translation) in relation.translations.iter().enumerate() {
            let node = nth(item(node, "translations"), i);
            let value = json_map! {
                "relation" => relation.id,
                "value" => translation.value,
                "source" => translation.source,
                "from" => map_or_null(&translation.from, item(node, "from")),
                "to" => map_or_null(&translation.to, item(node, "to")),
            };
            let at = self.spec.position_of_id(&translation.id, path);
            self.add((FactKind::Translation, "value"), &translation.id, "translates", value, &at);
        }
    }

    fn model(&mut self, model: &Document<Model>) {
        let context = &model.value.context;
        let tree = model.tree();
        for value_object in model.value.value_objects.iter().filter(|v| !v.convention.is_empty()) {
            let at = self.spec.position_of_name("value_object", &value_object.name, &model.path);
            let subject = format!("{context}.{}", value_object.name);
            self.add((FactKind::Convention, "value"), &subject, "has_convention", text_map(&value_object.convention), &at);
        }
        for (i, aggregate) in model.value.aggregates.iter().enumerate() {
            self.aggregate(aggregate, nth(item(tree.as_ref(), "aggregates"), i), context, &model.path);
        }
        for event in &model.value.events {
            self.event(event, context, &model.path);
        }
        for (i, policy) in model.value.policies.iter().enumerate() {
            self.policy(policy, nth(item(tree.as_ref(), "policies"), i), context, &model.path);
        }
    }

    fn aggregate(&mut self, aggregate: &Aggregate, node: Option<&Node>, context: &str, path: &str) {
        let subject = format!("{context}.{}", aggregate.name);
        let at = self.spec.position_of_name("aggregate", &aggregate.name, path);
        let value = json_map! {"root" => aggregate.root, "context" => context};
        self.add((FactKind::Component, "model"), &subject, "is_aggregate", value, &at);
        if !aggregate.states.is_empty() {
            self.add((FactKind::State, "model"), &subject, "has_states", JsonValue::strs(&aggregate.states), &at);
        }
        // 終わりの状態は、書いたときだけ事実にする。書いていない仕様の事実を増やさないため
        if !aggregate.terminal.is_empty() {
            let terminal_at = position_of(item(node, "terminal"), path).unwrap_or_else(|| at.clone());
            self.add((FactKind::State, "model"), &subject, "has_terminal_states", JsonValue::strs(&aggregate.terminal), &terminal_at);
        }
        for invariant in &aggregate.invariants {
            let value = json_map! {"id" => invariant.id, "statement" => invariant.statement, "context" => context};
            let at = self.spec.position_of_id(&invariant.id, path);
            self.add((FactKind::Contract, "model"), &subject, "has_invariant", value, &at);
        }
        for (i, command) in aggregate.commands.iter().enumerate() {
            self.command(command, nth(item(node, "commands"), i), (&subject, context), (&at, path));
        }
    }

    /// 操作と、その遷移。遷移は遷移元ごとに 1 件にし、has_command の値には含めない（遷移の無い操作の ID を変えないため）。
    fn command(&mut self, command: &Command, node: Option<&Node>, (subject, context): (&str, &str), (at, path): (&Position, &str)) {
        let value = json_map! {
            "name" => command.name,
            "emits" => list_or_null(&command.emits, item(node, "emits")),
            "context" => context,
        };
        self.add((FactKind::Capability, "model"), subject, "has_command", value, at);
        if command.to.is_empty() {
            return;
        }
        let command_at = position_of(node, path).unwrap_or_else(|| at.clone());
        for from in &command.from {
            let value = json_map! {"command" => command.name, "from" => *from, "to" => command.to, "context" => context};
            self.add((FactKind::State, "model"), subject, "has_transition", value, &command_at);
        }
    }

    fn event(&mut self, event: &Event, context: &str, path: &str) {
        let fields: Vec<String> = event.fields.iter().map(|f| format!("{}:{}", f.name, f.r#type)).collect();
        let value = json_map! {"version" => event.version, "published" => event.published, "context" => context, "fields" => fields};
        let at = self.spec.position_of_name("event", &event.name, path);
        self.add((FactKind::Capability, "contract"), &format!("{context}.{}", event.name), "is_event", value, &at);
    }

    fn policy(&mut self, policy: &Policy, node: Option<&Node>, context: &str, path: &str) {
        let mut items = vec![("id", JsonValue::str(&policy.id)), ("name", JsonValue::str(&policy.name)), ("context", JsonValue::str(context))];
        if let Some(order) = &policy.order {
            let node = item(node, "order");
            items.push(("before", list_or_null(&order.before, item(node, "before"))));
            items.push(("after", list_or_null(&order.after, item(node, "after"))));
        }
        let at = self.spec.position_of_id(&policy.id, path);
        self.add((FactKind::Contract, "model"), &format!("{context}.{}", policy.name), "is_policy", JsonValue::sorted_object(items), &at);
    }

    fn flow(&mut self, flow: &Document<Flow>) {
        let id = &flow.value.id;
        let steps: Vec<JsonValue> = flow.value.steps.iter().map(|s| json_map! {"context" => s.context, "via" => s.via}).collect();
        let at = self.spec.position_of_id(id, &flow.path);
        self.add((FactKind::Runtime, "flow"), id, "carries_through", json_map! {"value" => flow.value.carries, "steps" => steps}, &at);
        for promise in &flow.value.end_to_end {
            let at = self.spec.position_of_id(&promise.id, &flow.path);
            self.add((FactKind::Contract, "flow"), id, "promises", json_map! {"id" => promise.id, "tolerance" => promise.tolerance}, &at);
        }
    }

    /// 受入基準。主語は仕様に書いた ID のままにし、キーワードを除かない（POL-0303-AC-READ）。
    fn feature(&mut self, feature: &Document<Feature>) {
        for acceptance in &feature.value.acceptance {
            let value = json_map! {"requirement" => acceptance.requirement, "feature" => feature.value.id};
            let at = self.spec.position_of_id(&acceptance.id, &feature.path);
            self.add((FactKind::Trace, "spec"), &acceptance.id, "accepts", value, &at);
        }
    }
}

// 省いた項目は null、`[]`・`{}` と書いた項目は空の一覧・表にする。ID が変わるので、同じ扱いにしない。
// 仕様の型ではどちらも空になるので、もとの YAML の木で見分ける。

fn list_or_null(items: &[String], node: Option<&Node>) -> JsonValue {
    let written = !items.is_empty() || node.is_some_and(|n| n.kind == Kind::Seq);
    if written { JsonValue::strs(items) } else { JsonValue::Null }
}

fn map_or_null(items: &BTreeMap<String, String>, node: Option<&Node>) -> JsonValue {
    let written = !items.is_empty() || node.is_some_and(|n| n.kind == Kind::Map);
    if written { text_map(items) } else { JsonValue::Null }
}

fn text_map(items: &BTreeMap<String, String>) -> JsonValue {
    JsonValue::object(items.iter().map(|(key, value)| (key, JsonValue::str(value))))
}

/// 表の項目。
fn item<'a>(node: Option<&'a Node>, key: &str) -> Option<&'a Node> {
    node?.get(key)
}

/// 一覧の i 番目。
fn nth(node: Option<&Node>, i: usize) -> Option<&Node> {
    node.filter(|n| n.kind == Kind::Seq)?.content.get(i)
}

fn position_of(node: Option<&Node>, path: &str) -> Option<Position> {
    node.map(|n| Position::new(path, n.line))
}
