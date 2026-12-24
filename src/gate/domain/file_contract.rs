//! 集約 FileContract：1 つのファイルを書くときに守ることを、仕様だけから集めたもの（INV-0705-FROM-SPEC）。
//! 判定はしない。コードも読まないので、仕様が同じなら同じ結果になる。

use std::collections::BTreeSet;

use crate::observation::domain::code_scope::{CodePlace, is_in_scope, place_in};
use crate::specification::domain::context_map::{Context, Relation, Translation};
use crate::specification::domain::feature::{Feature, Requirement};
use crate::specification::domain::field::FieldCode;
use crate::specification::domain::flow::Flow;
use crate::specification::domain::model::Model;
use crate::specification::domain::project_law::{LawForbid, Polestar, ProjectLaw};
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::decision_link::{decision_ref, relates};
use crate::verdict::domain::finding::DecisionRef;

/// 受入基準の ID。テストの名前か直前のコメントに書くよう、AI に渡す。
type AcceptanceId = crate::specification::domain::identifier::AcceptanceId;

/// どのコードにも当てはまる組み込みの法則。設計判断を選ぶのに使う。
const CODE_LAWS: [&str; 6] = ["LAYER-DIRECTION", "CONTEXT-BOUNDARY", "CARRIES-TYPE", "MODEL-CODE-NAME", "AC-TEST", "POLESTAR-CLEAN"];

/// ファイルごとの約束。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileContract<'a> {
    /// 案件のルートからの相対パス
    pub file: String,
    /// 検査範囲のコードか
    pub in_scope: bool,
    /// 所属するコンテキストと層。対応が無ければ None で、下の項目はすべて空になる
    pub place: Option<CodePlace>,
    /// context-map.yaml に書いた、所属するコンテキスト
    pub context: Option<&'a Context>,
    /// 所属するコンテキストが上流か下流の関係。廃止したものは除く
    relations: Vec<&'a Relation>,
    /// 主語がこのファイルに当てはまる、案件の法則と、禁じること
    pub laws: Vec<(&'a ProjectLaw, &'a LawForbid)>,
    pub model: Option<&'a Model>,
    /// 所属するコンテキストを通る流れ。廃止したものは除く
    pub flows: Vec<&'a Flow>,
    pub requirements: Vec<TouchingRequirement<'a>>,
    /// 同じコンテキストと層の手本コード
    pub polestars: Vec<&'a Polestar>,
    pub decisions: Vec<DecisionRef>,
}

/// 所属するコンテキストか、その要素に触れる要求。
#[derive(Debug, Clone, PartialEq)]
pub struct TouchingRequirement<'a> {
    pub feature: &'a Feature,
    pub requirement: &'a Requirement,
    /// 受入基準の ID と then
    pub acceptance: Vec<(AcceptanceId, &'a str)>,
}

impl<'a> FileContract<'a> {
    /// 仕様から、ファイル path の約束を集める。
    pub fn collect(spec: &'a Spec, path: &str) -> FileContract<'a> {
        let mut contract = FileContract { file: path.to_string(), ..FileContract::default() };
        let Some(code) = spec.field.as_ref().and_then(|f| f.value.code.as_ref()) else { return contract };
        contract.in_scope = is_in_scope(code, path);
        let Some(place) = place_in(&code.contexts, path) else { return contract };
        let name = place.context.as_str();
        let map = spec.context_map.as_ref().map(|m| &m.value);
        contract.context = map.and_then(|m| m.contexts.iter().find(|c| c.name == name));
        contract.relations = relations_of(spec, name).filter(|r| r.status != "deprecated").collect();
        contract.laws = laws_for(spec, &place, contract.role());
        contract.model = model_of(spec, name);
        contract.flows = flows_through(spec, name).filter(|f| f.status != "deprecated").collect();
        let elements = elements_of(spec, name);
        contract.requirements = requirements_touching(spec, name, &elements);
        contract.polestars = polestars_at(spec, code, &place);
        contract.decisions = contract.related_decisions(spec, elements);
        contract.place = Some(place);
        contract
    }

    /// 所属するコンテキストの名前。対応が無ければ空。
    pub fn context_name(&self) -> &str {
        self.place.as_ref().map_or("", |p| &p.context)
    }

    pub fn layer(&self) -> &str {
        self.place.as_ref().map_or("", |p| &p.layer)
    }

    /// コンテキストの役割。書いていなければ空。
    pub fn role(&self) -> &'a str {
        self.context.map_or("", |c| &c.role)
    }

    /// 依存してよいコンテキストとの関係。
    pub fn upstream(&self) -> impl Iterator<Item = &'a Relation> {
        self.relations.iter().copied().filter(|r| r.downstream == self.context_name() && r.upstream != self.context_name())
    }

    /// このコンテキストに依存してよいコンテキストとの関係。
    pub fn downstream(&self) -> impl Iterator<Item = &'a Relation> {
        self.relations.iter().copied().filter(|r| r.upstream == self.context_name() && r.downstream != self.context_name())
    }

    /// 境界で値の規約を変える所のある関係と、その変換。
    pub fn translations(&self) -> impl Iterator<Item = (&'a Relation, &'a Translation)> {
        self.relations.iter().copied().flat_map(|r| r.translations.iter().map(move |t| (r, t)))
    }

    /// このファイルに当てはまる法則と、コンテキストの要素か触れる要求に関わる設計判断。
    fn related_decisions(&self, spec: &Spec, mut elements: BTreeSet<&'a str>) -> Vec<DecisionRef> {
        let laws: BTreeSet<&str> = CODE_LAWS.into_iter().chain(self.laws.iter().map(|(law, _)| law.id.as_str())).collect();
        let acceptance = self.requirements.iter().flat_map(|r| r.feature.acceptance.iter().filter(|a| a.requirement == r.requirement.id));
        elements.extend(acceptance.map(|a| a.id.as_str()));
        elements.extend(self.requirements.iter().flat_map(|r| [r.feature.id.as_str(), r.requirement.id.as_str()]));
        spec.decisions.iter().filter(|d| relates(spec, &d.value, &laws, &elements)).map(|d| decision_ref(spec, d)).collect()
    }
}

/// コンテキストが上流か下流の関係。
fn relations_of<'a>(spec: &'a Spec, context: &str) -> impl Iterator<Item = &'a Relation> {
    spec.context_map.iter().flat_map(|m| &m.value.relations).filter(move |r| r.upstream == context || r.downstream == context)
}

fn model_of<'a>(spec: &'a Spec, context: &str) -> Option<&'a Model> {
    spec.models.iter().map(|m| &m.value).find(|m| m.context == context)
}

fn flows_through<'a>(spec: &'a Spec, context: &str) -> impl Iterator<Item = &'a Flow> {
    spec.flows.iter().map(|f| &f.value).filter(move |f| f.steps.iter().any(|step| step.context == context))
}

/// 主語の条件がすべて、ファイルの所属と一致する法則。
fn laws_for<'a>(spec: &'a Spec, place: &CodePlace, role: &str) -> Vec<(&'a ProjectLaw, &'a LawForbid)> {
    let matches = |(key, value): (&String, &String)| match key.as_str() {
        "context" => *value == place.context,
        "role" => value == role,
        "layer" => *value == place.layer,
        _ => false,
    };
    let laws = spec.laws.iter().flat_map(|l| &l.value.laws);
    laws.filter_map(|law| Some((law, law.forbid.as_ref()?))).filter(|(_, forbid)| forbid.subject.iter().all(matches)).collect()
}

/// コンテキストの要素の ID と名前。廃止した関係と流れも含む。
fn elements_of<'a>(spec: &'a Spec, context: &'a str) -> BTreeSet<&'a str> {
    let mut elements = BTreeSet::from([context]);
    if let Some(model) = model_of(spec, context) {
        for aggregate in &model.aggregates {
            elements.insert(&aggregate.name);
            elements.extend(aggregate.invariants.iter().map(|i| i.id.as_str()));
            elements.extend(aggregate.commands.iter().map(|c| c.name.as_str()));
        }
        elements.extend(model.value_objects.iter().map(|v| v.name.as_str()));
        elements.extend(model.events.iter().map(|e| e.name.as_str()));
        elements.extend(model.policies.iter().map(|p| p.id.as_str()));
    }
    for relation in relations_of(spec, context) {
        elements.insert(&relation.id);
        elements.extend(relation.translations.iter().map(|t| t.id.as_str()));
    }
    for flow in flows_through(spec, context) {
        elements.insert(&flow.id);
        elements.extend(flow.end_to_end.iter().map(|e| e.id.as_str()));
    }
    elements
}

fn requirements_touching<'a>(spec: &'a Spec, context: &str, elements: &BTreeSet<&str>) -> Vec<TouchingRequirement<'a>> {
    let touches = |requirement: &Requirement| {
        requirement.touches.as_ref().is_some_and(|t| t.context == context || t.elements.iter().any(|e| elements.contains(e.as_str())))
    };
    let live = spec.features.iter().map(|f| &f.value).filter(|f| f.status != "deprecated");
    let pairs = live.flat_map(|feature| feature.requirements.iter().map(move |requirement| (feature, requirement)));
    let with_acceptance = |(feature, requirement): (&'a Feature, &'a Requirement)| {
        let own = feature.acceptance.iter().filter(|a| a.requirement == requirement.id);
        let acceptance = own.map(|a| (AcceptanceId::new(&a.id), a.then.as_str())).collect();
        TouchingRequirement { feature, requirement, acceptance }
    };
    pairs.filter(|(_, requirement)| touches(requirement)).map(with_acceptance).collect()
}

fn polestars_at<'a>(spec: &'a Spec, code: &FieldCode, place: &CodePlace) -> Vec<&'a Polestar> {
    let all = spec.polestars.iter().flat_map(|p| &p.value.polestars);
    all.filter(|p| place_in(&code.contexts, &p.path).as_ref() == Some(place)).collect()
}
