//! ROUTE-CONSISTENT：同じ 2 つのコンテキストを結ぶ経路が複数あるとき、どの経路でも値が同じになるかを、反例を探して確かめる。

use std::collections::BTreeSet;

use super::flow_index::{FLOWS_COMPLETE, FlowIndex, numbers};
use crate::foundation::domain::json::JsonValue;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::context_map::Relation;
use crate::verdict::domain::finding::{Finding, Gap};
use crate::verdict::domain::flow_calc::amount::Amount;
use crate::verdict::domain::flow_calc::route::{Counterexample, Route, find_counterexample};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

const LAW: &str = "ROUTE-CONSISTENT";
/// 2 つのコンテキストの間で計算する経路の上限。超えれば未観測にする。
const MAX_ROUTES: usize = 64;

/// 経路の通り道：コンテキストの並びと、その間の関係。
#[derive(Debug, Clone, Default)]
struct Path<'a> {
    contexts: Vec<&'a str>,
    relations: Vec<&'a str>,
}

/// 始めのコンテキストから、ある行き先へのすべての通り道。上限より 1 つ多いところまで数える。
struct Destination<'a> {
    context: &'a str,
    paths: Vec<Path<'a>>,
}

pub fn check(input: &JudgeInput) -> LawOutcome {
    let index = FlowIndex::new(input);
    let mut out = LawOutcome::default();
    let contexts = input.spec.context_map.iter().flat_map(|map| &map.value.contexts).map(|c| c.name.as_str());
    let contexts: Vec<&str> = contexts.collect();
    for value in carried_values(index.relations) {
        let relations: Vec<&Relation> = index.relations.iter().filter(|r| carries(r, value)).collect();
        for from in &contexts {
            let mut destinations = vec![];
            walk(&relations, &Path { contexts: vec![from], relations: vec![] }, &mut destinations);
            for to in destinations.iter().filter(|d| d.paths.len() > 1) {
                compare_paths(&index, value, to, &mut out);
            }
        }
    }
    out
}

/// 関係が運ぶ値。初めて出た順。
fn carried_values(relations: &[Relation]) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    let values = relations.iter().flat_map(|r| r.carries.iter().chain(r.translations.iter().map(|t| &t.value)));
    values.map(String::as_str).filter(|v| seen.insert(*v)).collect()
}

fn carries(relation: &Relation, value: &str) -> bool {
    relation.carries.iter().any(|v| v == value) || relation.translations.iter().any(|t| t.value == value)
}

/// 通り道を 1 つずつ先へ延ばし、行き先ごとに集める。同じコンテキストは 2 度通らない。
fn walk<'a>(relations: &[&'a Relation], path: &Path<'a>, destinations: &mut Vec<Destination<'a>>) {
    let current = path.contexts.last().copied();
    let mut used = BTreeSet::new();
    for relation in relations.iter().filter(|r| Some(r.upstream.as_str()) == current) {
        // 同じ ID の関係が 2 つあれば、最初のものだけを通る（重複は SPEC-ID が指摘する）
        if !used.insert(&relation.id) || path.contexts.contains(&relation.downstream.as_str()) {
            continue;
        }
        let mut longer = path.clone();
        longer.contexts.push(&relation.downstream);
        longer.relations.push(&relation.id);
        let at = destinations.iter().position(|d| d.context == relation.downstream).unwrap_or_else(|| {
            destinations.push(Destination { context: &relation.downstream, paths: vec![] });
            destinations.len() - 1
        });
        if destinations[at].paths.len() <= MAX_ROUTES {
            destinations[at].paths.push(longer.clone());
        }
        walk(relations, &longer, destinations);
    }
}

fn compare_paths(index: &FlowIndex, value: &str, to: &Destination, out: &mut LawOutcome) {
    let from = to.paths[0].contexts[0];
    let pair = format!("{from} から {} への {value} の", to.context);
    let mut unobserved = |reason: String| out.unobserved.push(Unobserved::new(format!("{pair}経路（{LAW}）"), reason));
    if to.paths.len() > MAX_ROUTES {
        return unobserved(format!("経路が {MAX_ROUTES} 本を超える"));
    }
    let routes = match to.paths.iter().map(|p| index.route(value, &p.contexts, &p.relations)).collect::<Result<Vec<Route>, String>>() {
        Ok(routes) => routes,
        Err(why) => return unobserved(why),
    };
    out.assume_once(FLOWS_COMPLETE);
    let trials = index.trials(&routes, None);
    match find_counterexample(&routes, &trials.inputs, Amount::ZERO, spread) {
        Some(found) => out.findings.push(inconsistent(index, value, to, &found)),
        None => out.assumptions.push(format!("{pair} {} 本の経路（{LAW}）は、{}", to.paths.len(), trials.tried)),
    }
}

/// 経路の終わりの値の、最大と最小の差。
fn spread(values: &[Vec<Amount>]) -> Amount {
    let ends = || values.iter().filter_map(|v| v.last().copied());
    ends().max().unwrap_or_default() - ends().min().unwrap_or_default()
}

fn inconsistent(index: &FlowIndex, value: &str, to: &Destination, found: &Counterexample) -> Finding {
    let ends: Vec<(String, Amount)> =
        to.paths.iter().zip(&found.values).map(|(path, values)| (path.contexts.join("→"), values.last().copied().unwrap_or_default())).collect();
    let by_route = ends.iter().map(|(route, end)| format!("{route} で {end}")).collect::<Vec<_>>().join("、");
    let message = format!("{} から {} への {value} は、経由する経路によって結果が変わります（{by_route}）", to.paths[0].contexts[0], to.context);
    let question = format!("{} が {value} の値を受け取る経路は、どれが正しいですか。経路ごとに結果が違ってよい理由はありますか", to.context);
    let paths = ends.iter().map(|(route, end)| JsonValue::object([("route", JsonValue::str(route)), ("value", JsonValue::Float(end.to_f64()))]));
    let mut seen = BTreeSet::new();
    let relations: Vec<&str> = to.paths.iter().flat_map(|p| &p.relations).copied().filter(|r| seen.insert(*r)).collect();
    let values = to.paths.iter().flat_map(|p| &p.contexts).map(|c| format!("{c}.{value}"));
    let subjects: Vec<String> = values.chain(relations.iter().map(|r| r.to_string())).collect();
    Finding {
        gap: Gap::Route,
        degree: found.max_gap.to_f64(),
        counterexample: Some(JsonValue::object([("lines", numbers(&found.lines)), ("paths", JsonValue::Array(paths.collect()))])),
        facts: index.facts_of(&subjects),
        ..Finding::error(LAW, message, question).at(relations.iter().filter_map(|id| index.position(id)))
    }
}
