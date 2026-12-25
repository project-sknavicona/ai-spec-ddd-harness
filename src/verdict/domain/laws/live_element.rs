//! 基点と比べる単位：仕様の要素ごとの、稼働中かどうかと内容。

use std::collections::BTreeMap;
use std::fmt::Debug;

use crate::specification::domain::context_map::ContextMap;
use crate::specification::domain::document::Document;
use crate::specification::domain::feature::Feature;
use crate::specification::domain::flow::Flow;
use crate::specification::domain::model::{Aggregate, Model};
use crate::specification::domain::position::Position;
use crate::specification::domain::spec::Spec;

/// 仕様の要素 1 つ。中に別の要素があれば、その内容は含めない（変わった要素だけを指せるように、分けて比べる）。
pub struct Element {
    /// 稼働中（live）か
    pub live: bool,
    /// 内容。同じかどうかだけを比べる
    pub content: String,
    pub at: Position,
    /// 変更要求の affects で、この要素を指せる書き方
    pub names: Vec<String>,
    /// この要素を含む要素の鍵。無ければ None
    pub parent: Option<String>,
}

/// 仕様の要素のすべて。鍵は ID で、ID の無い要素は `種類:名前`。
pub fn elements(spec: &Spec) -> BTreeMap<String, Element> {
    let mut collector = Collector { spec, elements: BTreeMap::new() };
    if let Some(map) = &spec.context_map {
        collector.context_map(map);
    }
    spec.models.iter().for_each(|m| collector.model(m));
    spec.flows.iter().for_each(|f| collector.flow(f));
    spec.features.iter().for_each(|f| collector.feature(f));
    collector.elements
}

/// 鍵から、メッセージに出す名前を取る。
pub fn shown_name(key: &str) -> &str {
    key.split_once(':').map_or(key, |(_, name)| name)
}

struct Collector<'a> {
    spec: &'a Spec,
    elements: BTreeMap<String, Element>,
}

impl Collector<'_> {
    fn add(&mut self, key: String, live: bool, content: &impl Debug, at: Position, names: &[&str], parent: Option<&str>) {
        let names = names.iter().map(|n| n.to_string()).collect();
        self.elements.insert(key, Element { live, content: format!("{content:?}"), at, names, parent: parent.map(str::to_string) });
    }

    /// ID のある要素を足す。
    fn add_id(&mut self, id: &str, live: bool, content: &impl Debug, file: &str, other_names: &[&str], parent: Option<&str>) {
        let at = self.spec.position_of_id(id, file);
        self.add(id.to_string(), live, content, at, &[&[id], other_names].concat(), parent);
    }

    fn is_live_context(&self, name: &str) -> bool {
        let contexts = self.spec.context_map.iter().flat_map(|map| &map.value.contexts);
        contexts.rev().find(|c| c.name == name).is_some_and(|c| c.status == "live")
    }

    fn context_map(&mut self, map: &Document<ContextMap>) {
        for context in &map.value.contexts {
            let at = self.spec.positions.of_name("context", &context.name).cloned().unwrap_or_else(|| Position::file_only(&map.path));
            self.add(format!("context:{}", context.name), context.status == "live", context, at, &[&context.name], None);
        }
        for relation in &map.value.relations {
            // 状態を書いていない関係は、両側のコンテキストが稼働中なら稼働中とみなす
            let both_live = || self.is_live_context(&relation.upstream) && self.is_live_context(&relation.downstream);
            let live = relation.status == "live" || (relation.status.is_empty() && both_live());
            let mut body = relation.clone();
            let translations = std::mem::take(&mut body.translations);
            self.add_id(&relation.id, live, &body, &map.path, &[], None);
            for t in &translations {
                // 関係ごと消えたときも変換を別に指摘するので、含む要素は書かない（0.9.19 と同じ）
                self.add_id(&t.id, live, t, &map.path, &[&relation.id], None);
            }
        }
    }

    fn model(&mut self, model: &Document<Model>) {
        let context = &model.value.context;
        let live = self.is_live_context(context);
        let file = Position::file_only(&model.path);
        for vo in &model.value.value_objects {
            let name = format!("{context}.{}", vo.name);
            self.add(format!("value_object:{name}"), live, vo, file.clone(), &[&vo.name, &name], None);
        }
        for aggregate in &model.value.aggregates {
            self.aggregate(aggregate, context, live, &model.path);
        }
        for event in &model.value.events {
            let name = format!("{context}.{}", event.name);
            self.add(format!("event:{name}"), live, event, file.clone(), &[&event.name, &name], None);
        }
        for policy in &model.value.policies {
            self.add_id(&policy.id, live, policy, &model.path, &[&policy.name], None);
        }
    }

    fn aggregate(&mut self, aggregate: &Aggregate, context: &str, live: bool, path: &str) {
        let name = format!("{context}.{}", aggregate.name);
        let key = format!("aggregate:{name}");
        let mut body = aggregate.clone();
        let (invariants, commands) = (std::mem::take(&mut body.invariants), std::mem::take(&mut body.commands));
        for command in &commands {
            let names = [command.name.as_str(), &aggregate.name, &name];
            self.add(format!("command:{name}.{}", command.name), live, command, Position::file_only(path), &names, Some(&key));
        }
        self.add(key.clone(), live, &body, Position::file_only(path), &[&aggregate.name, &name], None);
        for invariant in &invariants {
            self.add_id(&invariant.id, live, invariant, path, &[&aggregate.name, &name], Some(&key));
        }
    }

    fn flow(&mut self, flow: &Document<Flow>) {
        let Document { path, value: flow, .. } = flow;
        let live = flow.status == "live";
        let mut body = flow.clone();
        for promise in &std::mem::take(&mut body.end_to_end) {
            self.add_id(&promise.id, live, promise, path, &[&flow.id], Some(&flow.id));
        }
        self.add_id(&flow.id, live, &body, path, &[], None);
    }

    fn feature(&mut self, feature: &Document<Feature>) {
        let Document { path, value: feature, .. } = feature;
        let live = feature.status == "live";
        let mut body = feature.clone();
        for requirement in &std::mem::take(&mut body.requirements) {
            self.add_id(&requirement.id, live, requirement, path, &[&feature.id], Some(&feature.id));
        }
        for acceptance in &std::mem::take(&mut body.acceptance) {
            self.add_id(&acceptance.id, live, acceptance, path, &[&feature.id, &acceptance.requirement], Some(&feature.id));
        }
        self.add_id(&feature.id, live, &body, path, &[], None);
    }
}
