//! 流れと経路の法則が使う、仕様の引き方と、経路の組み立て。

use std::collections::{BTreeMap, BTreeSet};

use crate::foundation::domain::json::JsonValue;
use crate::observation::domain::fact::{Fact, FactId};
use crate::specification::domain::context_map::{Relation, Translation};
use crate::specification::domain::flow::FlowSearch;
use crate::specification::domain::position::Position;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::flow_calc::amount::Amount;
use crate::verdict::domain::flow_calc::convention::{Convention, RoundingRule, overlaid};
use crate::verdict::domain::flow_calc::route::{Route, RouteStep};
use crate::verdict::domain::flow_calc::trial_input::{TrialRange, boundary_inputs};
use crate::verdict::domain::input::JudgeInput;

/// 流れの法則が置く仮定。sdh は、宣言された流れしか検査しない。
pub const FLOWS_COMPLETE: &str = "流れの宣言に漏れが無い";

pub struct FlowIndex<'a> {
    pub spec: &'a Spec,
    pub relations: &'a [Relation],
    /// （コンテキスト, 値）→ 規約。空の規約は入れない
    conventions: BTreeMap<(&'a str, &'a str), &'a Convention>,
    facts: BTreeMap<&'a str, Vec<&'a Fact>>,
}

impl<'a> FlowIndex<'a> {
    pub fn new(input: &'a JudgeInput) -> FlowIndex<'a> {
        let spec = &input.spec;
        let objects = spec.models.iter().flat_map(|m| m.value.value_objects.iter().map(|vo| (m.value.context.as_str(), vo)));
        let mut facts: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
        for fact in &input.observed.facts {
            facts.entry(fact.subject()).or_default().push(fact);
        }
        FlowIndex {
            spec,
            relations: spec.context_map.as_ref().map_or(&[], |map| &map.value.relations),
            conventions: objects.filter(|(_, vo)| !vo.convention.is_empty()).map(|(context, vo)| ((context, vo.name.as_str()), &vo.convention)).collect(),
            facts,
        }
    }

    /// 関係を ID で引く。ID が重複していれば、後に書いたもの。
    pub fn relation(&self, id: &str) -> Option<&'a Relation> {
        self.relations.iter().rfind(|r| r.id == id)
    }

    /// コンテキストの値の規約。無ければ、未観測にする理由を返す。
    pub fn convention(&self, context: &str, value: &str) -> Result<&'a Convention, String> {
        self.conventions.get(&(context, value)).copied().ok_or_else(|| format!("{context} の {value} に規約（convention）が無い"))
    }

    /// ID の要素の位置。位置に入れないときは None。
    pub fn position(&self, id: &str) -> Option<Position> {
        self.spec.positions.of_id(id).cloned()
    }

    /// 値オブジェクトの位置。モデルの中に無ければ、モデルのファイル。
    pub fn value_position(&self, context: &str, value: &str) -> Option<Position> {
        let model = self.spec.models.iter().find(|m| m.value.context == context)?;
        Some(self.spec.positions.of_name_in("value_object", value, &model.path).cloned().unwrap_or_else(|| Position::file_only(&model.path)))
    }

    /// 主語の観測事実の ID。重複を除いて、ID の順に並べる。
    pub fn facts_of<S: AsRef<str>>(&self, subjects: &[S]) -> Vec<FactId> {
        let ids: BTreeSet<&FactId> = subjects.iter().filter_map(|s| self.facts.get(s.as_ref())).flatten().map(|f| f.id()).collect();
        ids.into_iter().cloned().collect()
    }

    /// コンテキストの並びと、その間の関係から、計算できる経路を作る。計算できなければ、その理由を返す。
    pub fn route(&self, value: &str, contexts: &[&str], relations: &[&str]) -> Result<Route, String> {
        let mut route = Route::default();
        let mut unit = String::new();
        for (i, context) in contexts.iter().enumerate() {
            let model = self.convention(context, value)?;
            let incoming = if i == 0 { None } else { self.relation(relations[i - 1]).and_then(|r| translation_of(r, value)) };
            let written = incoming.map_or_else(|| model.clone(), |t| overlaid(model, &t.to));
            let rule = RoundingRule::of(&written).map_err(|why| format!("{context}：{why}"))?;
            if !unit.is_empty() && !rule.unit.is_empty() && unit != rule.unit {
                return Err(format!("単位が {unit} から {} に変わる（単位の換算は、このバージョンでは計算できない）", rule.unit));
            }
            if !rule.unit.is_empty() {
                unit.clone_from(&rule.unit);
            }
            route.steps.push(RouteStep { rule, from_lines: incoming.is_some_and(|t| t.source == "raw") });
        }
        Ok(route)
    }

    /// 反例の探索で試す入力。検査範囲の search に、流れの search を重ねた範囲で作る。
    pub fn trials(&self, routes: &[Route], search: Option<&FlowSearch>) -> Trials {
        let field = self.spec.field.as_ref().and_then(|f| f.value.search.as_ref());
        let range = TrialRange::default().overridden(field).overridden(search);
        let mut inputs = boundary_inputs(routes.iter().flat_map(|r| &r.steps).map(|step| step.rule.scale));
        let tried = format!("境目の値 {} 組と、{range} で試し、反例なし", inputs.len());
        inputs.extend(range.inputs());
        Trials { inputs, tried }
    }
}

/// 反例の探索で試す入力。
pub struct Trials {
    pub inputs: Vec<Vec<Amount>>,
    /// 反例が無かったときに仮定として書く、試した範囲
    pub tried: String,
}

/// 関係の、値の変換。複数あれば最初のもの。
pub fn translation_of<'a>(relation: &'a Relation, value: &str) -> Option<&'a Translation> {
    relation.translations.iter().find(|t| t.value == value)
}

/// 反例の JSON に書く数の一覧。
pub fn numbers(amounts: &[Amount]) -> JsonValue {
    JsonValue::Array(amounts.iter().map(|a| JsonValue::Float(a.to_f64())).collect())
}
