//! FLOW-THROUGH：流れに沿って変換を順に適用し、通しの約束が成り立つかを、反例を探して確かめる。

use super::flow_index::{FLOWS_COMPLETE, FlowIndex, numbers};
use crate::foundation::domain::json::JsonValue;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::flow::{EndToEnd, Flow};
use crate::verdict::domain::finding::{Finding, Gap};
use crate::verdict::domain::flow_calc::amount::Amount;
use crate::verdict::domain::flow_calc::route::{Counterexample, Route, find_counterexample};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

const LAW: &str = "FLOW-THROUGH";

pub fn check(input: &JudgeInput) -> LawOutcome {
    let index = FlowIndex::new(input);
    let mut out = LawOutcome::default();
    for flow in input.spec.flows.iter().map(|f| &f.value) {
        let contexts: Vec<&str> = flow.steps.iter().map(|s| s.context.as_str()).collect();
        let relations: Vec<&str> = flow.steps.iter().skip(1).map(|s| s.via.as_str()).collect();
        // 無い関係は、SPEC-ID が指摘する
        if flow.end_to_end.is_empty() || contexts.is_empty() || relations.iter().any(|id| index.relation(id).is_none()) {
            continue;
        }
        match index.route(&flow.carries, &contexts, &relations) {
            Ok(route) => check_promises(&index, flow, &contexts, &relations, route, &mut out),
            Err(why) => out.unobserved.push(Unobserved::new(format!("{} の計算（{LAW}）", flow.id), why)),
        }
    }
    out
}

/// 流れの通しの約束を、1 つずつ確かめる。
fn check_promises(index: &FlowIndex, flow: &Flow, contexts: &[&str], relations: &[&str], route: Route, out: &mut LawOutcome) {
    out.assume_once(FLOWS_COMPLETE);
    let routes = [route];
    let trials = index.trials(&routes, flow.search.as_ref());
    let last = contexts.len() - 1;
    let subjects: Vec<String> =
        [flow.id.clone()].into_iter().chain(relations.iter().map(|r| r.to_string())).chain(contexts.iter().map(|c| format!("{c}.{}", flow.carries))).collect();
    for promise in &flow.end_to_end {
        let gap = |values: &[Vec<Amount>]| (values[0][last] - values[0][0]).abs();
        match find_counterexample(&routes, &trials.inputs, Amount::from_f64(promise.tolerance), gap) {
            Some(found) => out.findings.push(Finding {
                facts: index.facts_of(&subjects),
                ..broken_promise(flow, promise, contexts, &found).at([&flow.id, &promise.id].into_iter().filter_map(|id| index.position(id)))
            }),
            None => out.assumptions.push(format!("{} の {}（{LAW}）は、{}", flow.id, promise.id, trials.tried)),
        }
    }
}

fn broken_promise(flow: &Flow, promise: &EndToEnd, contexts: &[&str], found: &Counterexample) -> Finding {
    let values = &found.values[0];
    let last = contexts.len() - 1;
    let (from, to) = (contexts[0], contexts[last]);
    let message = format!(
        "{} の通しの約束 {}（ずれ {} 以内）が成り立ちません。{from} が {}、{to} が {} です",
        flow.id,
        promise.id,
        Amount::from_f64(promise.tolerance),
        values[0],
        values[last]
    );
    let question = format!("{to} の端数処理を {from} と一致させない理由はありますか。一致させないなら、通しの約束の許容差を見直しますか");
    let by_context = contexts.iter().zip(values).map(|(context, value)| (*context, JsonValue::Float(value.to_f64())));
    Finding {
        gap: Gap::Path,
        degree: found.max_gap.to_f64(),
        counterexample: Some(JsonValue::sorted_object([("lines", numbers(&found.lines))].into_iter().chain(by_context))),
        ..Finding::error(LAW, message, question)
    }
}
