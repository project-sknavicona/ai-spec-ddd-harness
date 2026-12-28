//! 集約 Impact：要素を変えると影響が及ぶ仕様・コード・テスト。
//! 今の仕様と観測事実の関係をたどった結果で、予測ではない。たどれない部分は、理由と一緒に出す（INV-0507-UNTRACED）。

pub mod origin;
pub mod reconfirmation;
mod relation_map;

use std::collections::BTreeSet;

use origin::{ImpactOrigin, Start};
use reconfirmation::Reconfirmation;
use relation_map::{Node, RelationMap};

use super::confirmed::SignoffMethod;
use super::deferred::DeferredFinding;
use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::observation::domain::fact::{Fact, FactKind};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::bundle::Bundle;
use crate::specification::domain::environment::EnvironmentContract;
use crate::specification::domain::spec::Spec;

/// どの影響範囲にも付ける「主張しないこと」。
const NON_CLAIMS: [&str; 3] = [
    "影響範囲は予測ではなく、今の仕様と観測事実の関連からたどった結果です",
    "たどれない部分に、影響が無いとは判定していません",
    "見直し始める工程と確認し直す工程成果物は、起点の要素がある場所だけから決めています（変更の内容は見ていません）",
];

/// 影響範囲を求めるのに使う値。
#[derive(Debug, Clone, Copy)]
pub struct ImpactSources<'a> {
    pub spec: &'a Spec,
    pub facts: &'a [Fact],
    /// 判定の結果の未観測
    pub unobserved: &'a [Unobserved],
    /// 判定の結果の、保留した指摘
    pub deferred: &'a [DeferredFinding],
    pub bundles: &'a [Bundle],
    pub signoff_methods: &'a [SignoffMethod],
}

/// 影響範囲。一覧は、ことわりが無ければ文字の順。
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    /// 起点の要素。書いた順
    pub origin: Vec<String>,
    /// 根拠の参照先から求めたときの、一致した根拠。ID や名前から求めたときは空
    pub basis: Vec<String>,
    /// 起点の環境契約の、使う場面と、崩れたときに起きること。起点に環境契約が無ければ空
    pub environments: Vec<ImpactedEnvironment>,
    /// 影響ありの仕様の要素
    pub spec: Vec<String>,
    /// 影響ありのコード。出どころ付き
    pub code: Vec<String>,
    /// 影響ありのテストのファイル
    pub tests: Vec<String>,
    /// 影響ありの受入基準。変更要求の承認では、これらのテストが通っていることを受領証で確認する
    pub acceptance: Vec<AcceptanceId>,
    /// 再実行するテスト
    pub retests: Vec<Retest>,
    /// 影響ありの目標（品質の目標と運用の項目）
    pub monitoring: Vec<String>,
    /// たどれない部分と、その理由
    pub untraceable: Vec<String>,
    /// 見直し始める工程と、確認し直す工程成果物
    pub reconfirmation: Reconfirmation,
    /// 主張しないこと
    pub non_claims: Vec<String>,
}

/// 起点の環境契約。たどれる要素が無くても、何が起きるかを示す（POL-0509-ENV-IMPACT）。
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactedEnvironment {
    pub contract: EnvironmentContract,
    /// 環境契約を指すテストの、名前とファイル
    pub tests: Vec<(String, String)>,
}

/// 再実行するテスト：影響ありの受入基準に結び付いた、コードの中のテスト。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Retest {
    pub acceptance: AcceptanceId,
    pub test: String,
    pub file: String,
}

impl Impact {
    /// 起点から、影響範囲を求める。起点が決まらなければ、その理由を返す。
    pub fn trace(sources: &ImpactSources, origin: ImpactOrigin) -> Result<Impact, String> {
        let spec = sources.spec;
        let map = RelationMap::new(spec, sources.facts);
        let start = Start::find(spec, origin)?;
        let (nodes, loose) = start_nodes(&map, &start.elements);
        // 変更要求なら、たどれる要素が 1 つも無くても、たどれない部分と見直し始める工程を出す
        if nodes.is_empty() && !start.from_change {
            return Err(origin.untraceable_reason(spec));
        }
        let reached = map.reached_from(nodes);
        let contexts: Vec<&str> = reached.iter().filter_map(|node| if let Node::Context(name) = node { Some(name.as_str()) } else { None }).collect();
        let labels = |wanted: fn(&Node) -> bool| sorted(reached.iter().filter(|node| wanted(node)).map(|node| map.label(node)));
        let acceptance: BTreeSet<AcceptanceId> = spec
            .features
            .iter()
            .flat_map(|f| &f.value.acceptance)
            .filter(|a| reached.contains(&Node::Id(a.id.clone())))
            .map(|a| AcceptanceId::new(&a.id))
            .collect();
        Ok(Impact {
            basis: start.basis,
            spec: labels(|node| matches!(node, Node::Id(_) | Node::Element(_) | Node::Context(_) | Node::Contract(_))),
            code: labels(|node| matches!(node, Node::Code(_))),
            tests: labels(|node| matches!(node, Node::Test(_))),
            retests: retests(&map, sources.facts, &acceptance),
            acceptance: acceptance.into_iter().collect(),
            monitoring: labels(|node| matches!(node, Node::Goal(_))),
            untraceable: untraceable(sources, &contexts, &loose, &start.elements),
            environments: environments(sources, &start.elements).map(|c| ImpactedEnvironment { tests: confirming_tests(sources.facts, c), contract: c.clone() }).collect(),
            reconfirmation: Reconfirmation::of(sources, &start.elements),
            origin: start.elements,
            non_claims: NON_CLAIMS.map(str::to_string).to_vec(),
        })
    }

    /// 影響ありの受入基準のうち、結び付いたテストが無いもの。
    pub fn untested(&self) -> impl Iterator<Item = &AcceptanceId> {
        self.acceptance.iter().filter(|id| !self.retests.iter().any(|retest| retest.acceptance == **id))
    }
}

/// 起点の要素に当たる節点と、たどる規則の無い要素。
/// 起点の要求が触れるコンテキストも加える。関係にすると、機能仕様から着いた要求でも戻ってしまうので、起点のときだけ加える。
fn start_nodes(map: &RelationMap, elements: &[String]) -> (Vec<Node>, Vec<String>) {
    let (mut nodes, mut loose) = (vec![], vec![]);
    for element in elements {
        let found = map.nodes_of(element);
        if found.is_empty() {
            loose.push(element.clone());
        }
        nodes.extend(found);
    }
    let touched: Vec<Node> = nodes.iter().filter_map(|node| map.context_touched_by(node)).collect();
    nodes.extend(touched);
    (nodes, loose)
}

fn retests(map: &RelationMap, facts: &[Fact], affected: &BTreeSet<AcceptanceId>) -> Vec<Retest> {
    let tested = facts.iter().filter(|f| f.kind() == FactKind::Trace && f.predicate() == "tested_by");
    let linked = tested.map(|f| Retest {
        acceptance: AcceptanceId::new(map.acceptance_in_spec(f.subject())),
        test: f.text("test").to_string(),
        file: f.text("file").to_string(),
    });
    linked.filter(|retest| affected.contains(&retest.acceptance)).collect::<BTreeSet<_>>().into_iter().collect()
}

/// 起点の要素のうちの環境契約。
fn environments<'a>(sources: &'a ImpactSources, origin: &'a [String]) -> impl Iterator<Item = &'a EnvironmentContract> {
    origin.iter().filter_map(|id| sources.spec.environment_contract(id))
}

fn confirming_tests(facts: &[Fact], contract: &EnvironmentContract) -> Vec<(String, String)> {
    let tests = facts.iter().filter(|f| f.kind() == FactKind::Trace && f.predicate() == "confirmed_by" && f.subject() == contract.number());
    tests.map(|f| (f.text("test").to_string(), f.text("file").to_string())).collect::<BTreeSet<_>>().into_iter().collect()
}

/// 環境契約に、影響をたどる先が書かれていないこと。
fn unlinked(spec: &Spec, contract: &EnvironmentContract) -> Option<String> {
    let mut touched = spec.features.iter().flat_map(|f| &f.value.requirements).filter_map(|r| r.touches.as_ref());
    let is_depended = touched.any(|t| t.contracts.contains(&contract.id));
    let missing = match (is_depended, contract.contexts.is_empty()) {
        (true, false) => return None,
        (false, true) => "依存する要求も、使うコンテキストも",
        (false, false) => "依存する要求が",
        (true, true) => "使うコンテキストが",
    };
    Some(format!("{}（{missing}書かれていない）", contract.id))
}

/// たどれない部分：検査対象外、着いたコンテキストの未観測、たどる規則の無い起点、たどる先を書いていない環境契約。
/// 保留した指摘の未観測は、関係をたどれないのではなく、名前がまだ無いと分かっているので入れない。
fn untraceable(sources: &ImpactSources, contexts: &[&str], loose: &[String], origin: &[String]) -> Vec<String> {
    let out_of_field = sources.spec.field.iter().flat_map(|f| &f.value.out_of_field).map(|o| format!("{}（検査対象外）", o.item));
    let deferred: Vec<Unobserved> = sources.deferred.iter().map(DeferredFinding::unobserved).collect();
    let unobserved = sources.unobserved.iter().filter(|u| contexts.iter().any(|context| u.what.contains(context)) && !deferred.contains(u));
    let unobserved = unobserved.map(|u| format!("{}（{}）", u.what, u.reason));
    let loose = loose.iter().map(|element| format!("{element}（関連をたどる規則が無い要素）"));
    let unlinked = environments(sources, origin).filter_map(|c| unlinked(sources.spec, c));
    sorted(out_of_field.chain(unobserved).chain(loose).chain(unlinked))
}

fn sorted(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut items: Vec<String> = items.collect();
    items.sort();
    items
}
