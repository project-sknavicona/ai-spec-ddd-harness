//! SPEC-BLUR：要求と受入基準が曖昧でないか。何に触れるか・処理の順序・検証できない語を見る。

use std::collections::BTreeSet;

use crate::specification::domain::feature::Requirement;
use crate::specification::domain::position::Position;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

const LAW: &str = "SPEC-BLUR";

/// 処理の順序に関わる語。
const ORDER_WORDS: [&str; 7] = ["前に", "後に", "してから", "より先", "の後", "before", "after"];

/// 検証できない語：読む人や場面で解釈が変わり、満たしたかを確かめられない。表記の違いは別の語として並べる。
const VAGUE_WORDS: [&str; 10] =
    ["適切に", "適切な", "速やかに", "すみやかに", "必要に応じて", "合理的な範囲", "原則として", "使いやすい", "法令を遵守", "法令遵守"];

pub fn check(input: &JudgeInput) -> LawOutcome {
    let spec = &input.spec;
    let ordered = ordered_policies(spec);
    let mut findings = vec![];
    for feature in &spec.features {
        for requirement in &feature.value.requirements {
            let at = spec.position_of_id(&requirement.id, &feature.path);
            findings.extend(vague(&requirement.id, "ears", &requirement.ears, &at));
            for (what, question) in unclear_touches(spec, requirement, &ordered) {
                findings.push(Finding::warning(LAW, format!("{}：{what}", requirement.id), question).at([&at]));
            }
        }
        for acceptance in &feature.value.acceptance {
            findings.extend(vague(&acceptance.id, "then", &acceptance.then, &spec.position_of_id(&acceptance.id, &feature.path)));
        }
    }
    LawOutcome { findings, ..Default::default() }
}

/// 順序（order）を書いた方針の、ID と名前。
fn ordered_policies(spec: &Spec) -> BTreeSet<&str> {
    let policies = spec.models.iter().flat_map(|m| &m.value.policies);
    let ordered = policies.filter(|p| p.order.as_ref().is_some_and(|o| !o.before.is_empty() || !o.after.is_empty()));
    ordered.flat_map(|p| [p.id.as_str(), p.name.as_str()]).collect()
}

/// 検証できない語があれば、1 つの文につき 1 件の警告にする。語は一覧の順に並べる。
fn vague(id: &str, item: &str, text: &str, at: &Position) -> Option<Finding> {
    let words: String = VAGUE_WORDS.iter().filter(|w| text.contains(**w)).map(|w| format!("「{w}」")).collect();
    if words.is_empty() {
        return None;
    }
    let message = format!("{id}：{item} に、検証できない語があります（{words}）");
    let question = format!("{words}は、何がどうなれば満たしたと言えますか。数・条件・例で書けますか");
    Some(Finding::warning(LAW, message, question).at([at]))
}

/// 要求が触れる要素（touches）の書き方で決まらないこと。メッセージの後半と問いの組で返す。
fn unclear_touches(spec: &Spec, requirement: &Requirement, ordered: &BTreeSet<&str>) -> Vec<(String, String)> {
    let Some(touches) = requirement.touches.as_ref().filter(|t| !t.elements.is_empty() || !t.flows.is_empty()) else {
        return vec![(
            "どの集約・方針・流れに触れるかが書かれていません（touches が無いか、コンテキストだけ）".into(),
            "この要求は、どのコンテキストの、どの集約か方針に触れますか。どの順で処理しますか".into(),
        )];
    };
    let mut unclear = vec![];
    if touches.flows.is_empty() {
        for value in touches.elements.iter().filter(|e| spec.positions.of_name("value_object", e).is_some()) {
            unclear.push((
                format!("値オブジェクト {value} に触れるのに、その値をやり取りする流れが書かれていません"),
                format!("{value} は、どの流れで、どのコンテキストへ運ばれますか"),
            ));
        }
    }
    let mentions_order = ORDER_WORDS.iter().any(|w| requirement.ears.contains(w));
    if mentions_order && !touches.elements.iter().any(|e| ordered.contains(e.as_str())) {
        unclear.push((
            "処理の順序に関わる言葉があるのに、順序（order）を持つ方針を参照していません".into(),
            "その順序は、どの方針で決まっていますか。方針に order として書きますか".into(),
        ));
    }
    unclear
}
