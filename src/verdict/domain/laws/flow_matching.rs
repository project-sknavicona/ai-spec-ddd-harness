//! 規約を文字として比べる法則：FLOW-PAIR・FLOW-UNTRANSLATED・ROUTE-DECL。すべてのキーを見る。

use super::flow_index::{FLOWS_COMPLETE, FlowIndex, translation_of};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::context_map::Translation;
use crate::verdict::domain::finding::{Finding, Gap};
use crate::verdict::domain::flow_calc::convention::{described, differing_keys};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// FLOW-PAIR：変換の from・to が、両側のモデルの規約と同じか。
pub fn pair(input: &JudgeInput) -> LawOutcome {
    let index = FlowIndex::new(input);
    let mut out = LawOutcome::default();
    for relation in index.relations {
        for t in &relation.translations {
            for (side, context, declared) in [("from", &relation.upstream, &t.from), ("to", &relation.downstream, &t.to)] {
                let model = match index.convention(context, &t.value) {
                    Ok(model) => model,
                    Err(reason) => {
                        out.unobserved.push(Unobserved::new(format!("{} の {side} の照合（FLOW-PAIR）", t.id), reason));
                        continue;
                    }
                };
                let keys = differing_keys(declared, model);
                if keys.is_empty() {
                    continue;
                }
                let message = format!(
                    "{} の {side}（{}）が、{context} の {} の規約（{}）と違います",
                    t.id,
                    described(declared, &keys),
                    t.value,
                    described(model, &keys)
                );
                let question = "変換の宣言と、モデルの規約のどちらが正しいですか。モデルの規約を変えたなら、変換も直しますか";
                out.findings.push(Finding {
                    gap: Gap::Path,
                    degree: keys.len() as f64,
                    facts: index.facts_of(&[t.id.clone(), format!("{context}.{}", t.value)]),
                    ..Finding::error("FLOW-PAIR", message, question).at([index.position(&t.id), index.value_position(context, &t.value)].into_iter().flatten())
                });
            }
        }
    }
    out
}

/// FLOW-UNTRANSLATED：流れの隣り合うコンテキストで規約が変わるとき、変換に書いてあるか。
pub fn untranslated(input: &JudgeInput) -> LawOutcome {
    let index = FlowIndex::new(input);
    let mut out = LawOutcome::default();
    for flow in input.spec.flows.iter().map(|f| &f.value) {
        let value = &flow.carries;
        for pair in flow.steps.windows(2) {
            let (from, to) = (&pair[0].context, &pair[1].context);
            // 無い関係は、SPEC-ID が指摘する
            let Some(relation) = index.relation(&pair[1].via) else { continue };
            let (upstream, downstream) = match (index.convention(from, value), index.convention(to, value)) {
                (Ok(upstream), Ok(downstream)) => (upstream, downstream),
                (Err(reason), _) | (_, Err(reason)) => {
                    out.unobserved.push(Unobserved::new(format!("{} の {from} → {to} の照合（FLOW-UNTRANSLATED）", flow.id), reason));
                    continue;
                }
            };
            out.assume_once(FLOWS_COMPLETE);
            let translation = translation_of(relation, value);
            let is_declared = |key: &String| translation.is_some_and(|t| t.from.contains_key(key) || t.to.contains_key(key));
            let keys: Vec<String> = differing_keys(upstream, downstream).into_iter().filter(|key| !is_declared(key)).collect();
            if keys.is_empty() {
                continue;
            }
            let place = match translation {
                Some(t) => format!("変換 {} に書かれていません", t.id),
                None => format!("関係 {} に変換がありません", relation.id),
            };
            let message =
                format!("{} の {from} → {to} で、{value} の規約（{} → {}）が変わるのに、{place}", flow.id, described(upstream, &keys), described(downstream, &keys));
            let question = format!("{from} と {to} で {value} の規約が違うのは意図したものですか。意図したなら、どう移すかを変換に書けますか");
            out.findings.push(Finding {
                gap: Gap::Path,
                degree: keys.len() as f64,
                facts: index.facts_of(&[flow.id.clone(), relation.id.clone(), format!("{from}.{value}"), format!("{to}.{value}")]),
                ..Finding::error("FLOW-UNTRANSLATED", message, question).at([&flow.id, &relation.id].into_iter().filter_map(|id| index.position(id)))
            });
        }
    }
    out
}

/// ROUTE-DECL：同じ関係の、同じ値の変換が、互いに違う内容で書かれていないか。最初の変換と、ほかの変換を比べる。
pub fn conflicting_translations(input: &JudgeInput) -> LawOutcome {
    let index = FlowIndex::new(input);
    let mut out = LawOutcome::default();
    for relation in index.relations {
        // 値の初めて出た順に、その値の変換をまとめて見る
        for (i, first) in relation.translations.iter().enumerate() {
            if relation.translations[..i].iter().any(|t| t.value == first.value) {
                continue;
            }
            for other in relation.translations[i + 1..].iter().filter(|t| t.value == first.value && !is_same(first, t)) {
                let message =
                    format!("関係 {} に、{} の変換 {} と {} が、互いに違う内容で宣言されています", relation.id, first.value, first.id, other.id);
                let question = "どちらの変換が正しいですか。使い分けがあるなら、関係を分けて宣言できますか";
                out.findings.push(Finding {
                    gap: Gap::Route,
                    facts: index.facts_of(&[&first.id, &other.id]),
                    ..Finding::error("ROUTE-DECL", message, question).at([&first.id, &other.id].into_iter().filter_map(|id| index.position(id)))
                });
            }
        }
    }
    out
}

/// 値の求め方が同じ変換か。理由と根拠の違いは無視し、値の前後の空白は違いとみなす。
fn is_same(a: &Translation, b: &Translation) -> bool {
    a.source == b.source && a.from == b.from && a.to == b.to
}
