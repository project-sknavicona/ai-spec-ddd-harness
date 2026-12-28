//! 「変えると影響が及ぶ」という向きの関係の表。仕様と観測事実から作る。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::observation::domain::fact::{Fact, FactKind, Origin};
use crate::specification::domain::context_map::ContextMap;
use crate::specification::domain::feature::Feature;
use crate::specification::domain::identifier::number_part;
use crate::specification::domain::model::Model;
use crate::specification::domain::spec::Spec;

/// 関係でつなぐもの。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    /// ID のある仕様の要素
    Id(String),
    /// 名前で呼ぶ要素（集約・値オブジェクト）。`コンテキスト.名前`
    Element(String),
    Context(String),
    /// 公開契約
    Contract(String),
    /// 目標の ID
    Goal(String),
    /// コードのパッケージ・部品か、目視のソース
    Code(String),
    /// テストのファイル
    Test(String),
}

impl Node {
    fn element(context: &str, name: &str) -> Node {
        Node::Element(format!("{context}.{name}"))
    }

    /// 起点に書いた文字列を、そのまま節点とみなす。`ctx:` などを前に付けて種類を指定した書き方も受け取る（0.9.19 と同じ）。
    fn written(text: &str) -> Node {
        type Kind = fn(String) -> Node;
        let kinds: [(&str, Kind); 6] =
            [("ctx:", Node::Context), ("el:", Node::Element), ("con:", Node::Contract), ("mon:", Node::Goal), ("code:", Node::Code), ("test:", Node::Test)];
        let of_kind = kinds.iter().find_map(|(prefix, node)| Some(node(text.strip_prefix(prefix)?.to_string())));
        of_kind.unwrap_or_else(|| Node::Id(text.to_string()))
    }
}

/// 関係の表。
#[derive(Default)]
pub struct RelationMap {
    /// 節点 → それを変えると影響が及ぶ節点。どの節点もキーにある
    affected: BTreeMap<Node, BTreeSet<Node>>,
    /// 集約と値オブジェクトの名前 → 節点。同じ名前が複数のコンテキストにあり得る
    named: BTreeMap<String, Vec<Node>>,
    /// 要求の ID → 触れるコンテキスト
    touched_contexts: BTreeMap<String, String>,
    /// コードと目標の、結果に出す形
    labels: BTreeMap<Node, String>,
    /// 受入基準の番号の部分 → 仕様の ID。テストは番号の部分で受入基準を指す
    acceptance: BTreeMap<String, String>,
    /// 環境契約の番号の部分 → 仕様の ID
    environments: BTreeMap<String, String>,
}

impl RelationMap {
    pub fn new(spec: &Spec, facts: &[Fact]) -> RelationMap {
        let mut map = RelationMap::default();
        spec.context_map.iter().for_each(|m| map.add_context_map(&m.value));
        spec.models.iter().for_each(|m| map.add_model(&m.value));
        for flow in spec.flows.iter().map(|f| &f.value) {
            // 関係を変えると、それを通る流れに及ぶ
            flow.steps.iter().for_each(|step| map.add_ids(&step.via, &flow.id));
            flow.end_to_end.iter().for_each(|promise| map.add_ids(&flow.id, &promise.id));
        }
        for (name, contexts) in spec.contracts() {
            let contract = Node::Contract(name.to_string());
            map.add_node(&contract);
            contexts.into_iter().for_each(|context| map.add(&contract, Node::Context(context.to_string())));
        }
        map.add_environments(spec);
        spec.features.iter().for_each(|f| map.add_feature(spec, &f.value));
        map.add_goals(spec);
        facts.iter().for_each(|fact| map.add_fact(fact));
        map
    }

    /// from を変えると to に影響が及ぶ、という関係を足す。
    fn add(&mut self, from: &Node, to: Node) {
        let is_blank = |node: &Node| matches!(node, Node::Id(id) if id.is_empty());
        if is_blank(from) || is_blank(&to) || *from == to {
            return;
        }
        self.add_node(&to);
        self.affected.entry(from.clone()).or_default().insert(to);
    }

    fn add_ids(&mut self, from: &str, to: &str) {
        self.add(&Node::Id(from.to_string()), Node::Id(to.to_string()));
    }

    fn add_node(&mut self, node: &Node) {
        self.affected.entry(node.clone()).or_default();
    }

    /// 関係を変えると、下流が受け取るものが変わる。上流には及ばないので、下流にだけつなぐ。
    fn add_context_map(&mut self, context_map: &ContextMap) {
        for relation in &context_map.relations {
            let downstream = Node::Context(relation.downstream.clone());
            self.add(&Node::Id(relation.id.clone()), downstream.clone());
            for translation in &relation.translations {
                self.add_ids(&translation.id, &relation.id);
                self.add(&Node::Id(translation.id.clone()), downstream.clone());
            }
        }
    }

    fn add_model(&mut self, model: &Model) {
        let context = Node::Context(model.context.clone());
        for aggregate in &model.aggregates {
            let element = Node::element(&model.context, &aggregate.name);
            aggregate.invariants.iter().for_each(|invariant| self.add(&Node::Id(invariant.id.clone()), element.clone()));
        }
        for name in model.aggregates.iter().map(|a| &a.name).chain(model.value_objects.iter().map(|v| &v.name)) {
            let element = Node::element(&model.context, name);
            self.add(&element, context.clone());
            self.named.entry(name.clone()).or_default().push(element);
        }
        model.policies.iter().for_each(|policy| self.add(&Node::Id(policy.id.clone()), context.clone()));
    }

    /// 前提が崩れると、使うコンテキストに及ぶ。
    fn add_environments(&mut self, spec: &Spec) {
        for contract in spec.environment_contracts() {
            let node = Node::Id(contract.id.clone());
            self.add_node(&node);
            contract.contexts.iter().for_each(|context| self.add(&node, Node::Context(context.clone())));
            self.environments.insert(contract.number().to_string(), contract.id.clone());
        }
    }

    /// 流れ・要素・公開契約・環境契約を変えると、それに触れる機能仕様に及ぶ。逆向きにはたどらない。
    fn add_feature(&mut self, spec: &Spec, feature: &Feature) {
        for requirement in &feature.requirements {
            self.add_ids(&feature.id, &requirement.id);
            let Some(touches) = &requirement.touches else { continue };
            if !touches.context.is_empty() {
                self.touched_contexts.insert(requirement.id.clone(), touches.context.clone());
            }
            let feature = Node::Id(feature.id.clone());
            touches.flows.iter().for_each(|flow| self.add(&Node::Id(flow.clone()), feature.clone()));
            for name in &touches.contracts {
                let contract = if spec.environment_contract(name).is_some() { Node::Id(name.clone()) } else { Node::Contract(name.clone()) };
                self.add(&contract, feature.clone());
            }
            touches.elements.iter().for_each(|element| self.add_from_element(spec, element, &feature));
        }
        for acceptance in &feature.acceptance {
            self.add_ids(&feature.id, &acceptance.id);
            self.add_ids(&acceptance.requirement, &acceptance.id);
            self.acceptance.insert(number_part(&acceptance.id).to_string(), acceptance.id.clone());
        }
    }

    /// 関わる要素を変えると、その目標で見張っているものに及ぶ。目標から先へはたどらない。
    fn add_goals(&mut self, spec: &Spec) {
        for (file, target) in spec.targets().filter(|(_, target)| !target.id.is_empty()) {
            let goal = Node::Goal(target.id.clone());
            let kind = if spec.quality.as_ref().is_some_and(|q| q.path == file) { "品質の目標" } else { "運用の項目" };
            self.labels.insert(goal.clone(), format!("{}（{kind}）", target.id));
            self.add_node(&goal);
            for element in &target.relates_to {
                self.add_from_element(spec, element, &goal);
                if spec.positions.of_name("context", element).is_some() {
                    self.add(&Node::Context(element.clone()), goal.clone());
                }
            }
        }
    }

    /// 要素（ID か、集約・値オブジェクトの名前）を変えると to に及ぶ、という関係を足す。
    fn add_from_element(&mut self, spec: &Spec, element: &str, to: &Node) {
        if spec.positions.of_id(element).is_some() {
            self.add(&Node::Id(element.to_string()), to.clone());
        }
        for from in self.named.get(element).cloned().unwrap_or_default() {
            self.add(&from, to.clone());
        }
    }

    fn add_fact(&mut self, fact: &Fact) {
        let context = fact.text("context");
        if fact.kind() == FactKind::Component && matches!(fact.predicate(), "is_package" | "is_unit") && !context.is_empty() {
            let code = Node::Code(fact.subject().to_string());
            let read_by = match fact.origin() {
                Origin::Telescope => "コード解析",
                Origin::Visual => "目視",
                Origin::Spec => "仕様",
            };
            self.labels.insert(code.clone(), format!("{}（{read_by}）", fact.subject()));
            self.add(&Node::Context(context.to_string()), code);
        } else if fact.kind() == FactKind::Trace && fact.predicate() == "tested_by" {
            let acceptance = Node::Id(self.acceptance_in_spec(fact.subject()).to_string());
            self.add(&acceptance, Node::Test(fact.text("file").to_string()));
        } else if fact.kind() == FactKind::Trace && fact.predicate() == "confirmed_by" {
            // 仕様に無い番号のテストは、どこからも着かないのでつながない
            if let Some(id) = self.environments.get(fact.subject()).cloned() {
                self.add(&Node::Id(id), Node::Test(fact.text("file").to_string()));
            }
        } else if fact.origin() == Origin::Visual {
            let context = if context.is_empty() { fact.text("from_context") } else { context };
            if !context.is_empty() {
                let source = fact.source().as_str();
                let file = source.rsplit_once(':').map_or(source, |(file, _)| file);
                let code = Node::Code(file.to_string());
                self.labels.entry(code.clone()).or_insert_with(|| format!("{file}（目視）"));
                self.add(&Node::Context(context.to_string()), code);
            }
        }
    }

    /// テストが指す受入基準の、仕様の ID。仕様に無ければ、テストに書いてあるまま。
    pub fn acceptance_in_spec<'a>(&'a self, written: &'a str) -> &'a str {
        self.acceptance.get(written).map_or(written, String::as_str)
    }

    /// 起点の要素に当たる節点。たどる規則が無ければ空。
    pub fn nodes_of(&self, element: &str) -> Vec<Node> {
        let known = |node: Node| self.affected.contains_key(&node).then_some(node);
        // 公開契約は、集約やコンテキストと同じ名前のことがあるので、契約とほかの要素の両方から始める
        let contract = known(Node::Contract(element.to_string()));
        let single = || known(Node::written(element)).or_else(|| known(Node::Goal(element.to_string())));
        let in_context = || known(Node::Context(element.to_string())).or_else(|| known(Node::Element(element.to_string())));
        let others = match single() {
            Some(node) => vec![node],
            None => self.named.get(element).cloned().unwrap_or_else(|| in_context().into_iter().collect()),
        };
        contract.into_iter().chain(others).collect()
    }

    /// 要求が触れるコンテキスト。関係の表にあるものだけを返す。
    pub fn context_touched_by(&self, node: &Node) -> Option<Node> {
        let Node::Id(id) = node else { return None };
        let context = Node::Context(self.touched_contexts.get(id)?.clone());
        self.affected.contains_key(&context).then_some(context)
    }

    /// 起点から着く節点のすべて。起点を含む。
    /// コンテキストからは、そのコードと、見張る目標にだけ進む。ほかの要素へも進むと、ほとんどすべてに着いてしまう。
    pub fn reached_from(&self, start: Vec<Node>) -> BTreeSet<Node> {
        let mut reached: BTreeSet<Node> = start.iter().cloned().collect();
        let mut waiting = VecDeque::from(start);
        while let Some(from) = waiting.pop_front() {
            for to in self.affected.get(&from).into_iter().flatten() {
                let goes = !matches!(from, Node::Context(_)) || matches!(to, Node::Code(_) | Node::Goal(_));
                if goes && reached.insert(to.clone()) {
                    waiting.push_back(to.clone());
                }
            }
        }
        reached
    }

    /// 結果に出す形。
    pub fn label(&self, node: &Node) -> String {
        match node {
            Node::Id(name) | Node::Element(name) | Node::Test(name) => name.clone(),
            Node::Context(name) => format!("コンテキスト {name}"),
            Node::Contract(name) => format!("公開契約 {name}"),
            Node::Goal(_) | Node::Code(_) => self.labels.get(node).cloned().unwrap_or_default(),
        }
    }
}
