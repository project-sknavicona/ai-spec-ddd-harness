//! 影響範囲（`sdh impact` の結果）を、文字と JSON にする。

use crate::foundation::domain::json::{self, JsonValue};
use crate::verdict::domain::impact::Impact;
use crate::verdict::domain::impact::reconfirmation::Reconfirmation;
use crate::verdict::domain::step::Step;

/// 文字の出力。節は、0 件でも省かない。「一致した根拠」だけは、根拠から求めたときに出す。
pub fn impact_text(impact: &Impact) -> String {
    let mut out = format!("起点：{}\n", impact.origin.join("・"));
    if !impact.basis.is_empty() {
        add_section(&mut out, "一致した根拠", &impact.basis);
    }
    add_section(&mut out, "影響あり（仕様）", &impact.spec);
    add_section(&mut out, "影響あり（コード）", &impact.code);
    add_section(&mut out, "影響あり（テスト）", &impact.tests);
    add_section(&mut out, "再実行するテスト（影響ありの受入基準に結び付いたテスト）", &retests(impact));
    add_section(&mut out, "影響あり（監視）", &impact.monitoring);
    add_section(&mut out, "たどれない部分", &impact.untraceable);
    add_reconfirmation(&mut out, &impact.reconfirmation);
    impact.non_claims.iter().for_each(|claim| out.push_str(&format!("※ {claim}\n")));
    out
}

fn add_section(out: &mut String, title: &str, items: &[String]) {
    out.push_str(&format!("{title}：\n"));
    if items.is_empty() {
        out.push_str("  （なし）\n");
    }
    items.iter().for_each(|item| out.push_str(&format!("  {item}\n")));
}

fn retests(impact: &Impact) -> Vec<String> {
    let tested = impact.retests.iter().map(|t| format!("{}  {}（{}）", t.acceptance, t.test, t.file));
    let untested = impact.untested().map(|id| format!("{id}  （結び付いたテストがありません）"));
    let mut lines: Vec<String> = tested.chain(untested).collect();
    lines.sort();
    lines
}

fn add_reconfirmation(out: &mut String, again: &Reconfirmation) {
    let first = match again.step {
        Some(step) => format!("{}（{} の成果物から見直す）", step.label(), step.bundle()),
        None => "決まらない（起点に、工程 1〜4 の成果物の要素が無い）".to_string(),
    };
    let steps = again.elements.iter().map(|(element, step)| format!("{element}：{}", step.map_or("工程の成果物ではない".to_string(), Step::label)));
    add_section(out, &format!("見直し始める工程：{first}。要素ごとの工程"), &steps.collect::<Vec<_>>());
    let bundles = again.bundles.iter().map(|b| format!("{}（{}。{}）", b.name, b.kind.text(), b.reason.text()));
    add_section(out, "確認し直す工程成果物", &bundles.collect::<Vec<_>>());
}

/// JSON の出力。0 件の一覧も `[]` で出す。
pub fn impact_json(impact: &Impact) -> String {
    let acceptance: Vec<&str> = impact.acceptance.iter().map(|id| id.as_str()).collect();
    let retests = impact.retests.iter().map(|t| {
        JsonValue::object([("acceptance", JsonValue::str(t.acceptance.as_str())), ("test", JsonValue::str(&t.test)), ("file", JsonValue::str(&t.file))])
    });
    json::pretty(&JsonValue::object([
        ("origin", JsonValue::strs(&impact.origin)),
        ("basis", JsonValue::strs(&impact.basis)),
        ("spec", JsonValue::strs(&impact.spec)),
        ("code", JsonValue::strs(&impact.code)),
        ("tests", JsonValue::strs(&impact.tests)),
        ("acceptance", JsonValue::strs(&acceptance)),
        ("retests", JsonValue::Array(retests.collect())),
        ("monitoring", JsonValue::strs(&impact.monitoring)),
        ("untraceable", JsonValue::strs(&impact.untraceable)),
        ("rework", reconfirmation_json(&impact.reconfirmation)),
        ("non_claims", JsonValue::strs(&impact.non_claims)),
    ]))
}

fn reconfirmation_json(again: &Reconfirmation) -> JsonValue {
    let elements = again.elements.iter().map(|(element, step)| JsonValue::object([("element", JsonValue::str(element)), ("step", step_json(*step))]));
    let bundles = again.bundles.iter().map(|b| {
        JsonValue::object([("bundle", JsonValue::str(b.name.to_string())), ("kind", JsonValue::str(b.kind.text())), ("reason", JsonValue::str(b.reason.text()))])
    });
    JsonValue::object([
        ("step", step_json(again.step)),
        ("elements", JsonValue::Array(elements.collect())),
        ("bundles", JsonValue::Array(bundles.collect())),
    ])
}

fn step_json(step: Option<Step>) -> JsonValue {
    let Some(step) = step else { return JsonValue::Null };
    JsonValue::object([("number", JsonValue::Int(step.number())), ("title", JsonValue::str(step.title())), ("bundle", JsonValue::str(step.bundle()))])
}
