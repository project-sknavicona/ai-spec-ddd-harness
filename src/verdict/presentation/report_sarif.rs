//! 判定の結果を SARIF 2.1.0（静的解析の結果を交換する標準の形）にする。GitHub の code scanning などに載せるために使う。
//! 基点との比較と検査範囲の情報は、書く場所が無いので出さない。

use std::collections::BTreeSet;

use super::report_json::{deadline_items, decisions_item};
use super::report_text::decision_text;
use crate::foundation::domain::json::{JsonValue, pretty};
use crate::specification::domain::builtin_law::builtin_title;
use crate::specification::domain::project_law::Laws;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::report::Report;

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";

/// `sdh check --format sarif` の出力。project は案件の法則で、規則の説明（title）に使う。仕様を読めなければ None。
pub fn sarif(report: &Report, project: Option<&Laws>, tool_version: &str) -> String {
    // 規則は、指摘に出た法則だけを ID の順に並べる
    let laws: Vec<&str> = report.findings.iter().map(|f| f.law.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
    let driver = JsonValue::object([
        ("name", JsonValue::str("sdh")),
        ("version", JsonValue::str(tool_version)),
        ("rules", JsonValue::Array(laws.iter().map(|id| rule(id, project)).collect())),
    ]);
    let index = |law: &str| laws.iter().position(|id| *id == law).unwrap_or_default();
    let run = JsonValue::object([
        ("tool", JsonValue::object([("driver", driver)])),
        ("invocations", JsonValue::Array(vec![invocation(report)])),
        ("results", JsonValue::Array(report.findings.iter().map(|f| result(f, index(&f.law))).collect())),
        (
            "properties",
            JsonValue::object([
                ("verdict", JsonValue::str(report.verdict.name())),
                ("assumptions", JsonValue::strs(&report.assumptions)),
                ("non_claims", JsonValue::strs(&report.non_claims)),
            ]),
        ),
    ]);
    pretty(&JsonValue::object([("$schema", JsonValue::str(SCHEMA)), ("version", JsonValue::str("2.1.0")), ("runs", JsonValue::Array(vec![run]))]))
}

fn message(text: impl Into<String>) -> JsonValue {
    JsonValue::object([("text", JsonValue::str(text))])
}

/// 実行の情報。未観測は、実行中の知らせとして出す。
fn invocation(report: &Report) -> JsonValue {
    let note = |what: &str, reason: &str| JsonValue::object([("level", JsonValue::str("note")), ("message", message(format!("未観測：{what}（{reason}）")))]);
    let notes: Vec<JsonValue> = report.unobserved.iter().map(|u| note(&u.what, &u.reason)).collect();
    let mut items = vec![("executionSuccessful", JsonValue::Bool(true))];
    if !notes.is_empty() {
        items.push(("toolExecutionNotifications", JsonValue::Array(notes)));
    }
    JsonValue::object(items)
}

/// 法則 1 つ。組み込みの法則には決まった説明、案件の法則には title を付ける。
fn rule(id: &str, project: Option<&Laws>) -> JsonValue {
    let own_title = || project?.laws.iter().find(|law| law.id == id).map(|law| law.title.as_str());
    let mut items = vec![("id", JsonValue::str(id))];
    items.extend(builtin_title(id).or_else(own_title).map(|title| ("shortDescription", message(title))));
    JsonValue::object(items)
}

fn result(finding: &Finding, rule_index: usize) -> JsonValue {
    let mut lines = vec![finding.message.clone()];
    if !finding.question.is_empty() {
        lines.push(format!("問い：{}", finding.question));
    }
    lines.extend(finding.decisions.iter().map(decision_text));
    let mut items = vec![
        ("ruleId", JsonValue::str(&finding.law)),
        ("ruleIndex", JsonValue::Int(rule_index as i64)),
        ("level", JsonValue::str(finding.severity.name())),
        ("message", message(lines.join("\n"))),
    ];
    let mut places = finding.trace.iter().filter(|at| !at.is_empty()).map(|at| location(at));
    items.extend(places.next().map(|first| ("locations", JsonValue::Array(vec![first]))));
    let related: Vec<JsonValue> = places.collect();
    if !related.is_empty() {
        items.push(("relatedLocations", JsonValue::Array(related)));
    }
    if finding.is_accepted() {
        let suppression = JsonValue::object([("kind", JsonValue::str("external")), ("status", JsonValue::str("accepted"))]);
        items.push(("suppressions", JsonValue::Array(vec![suppression])));
    }
    let mut properties = vec![
        ("gap", JsonValue::str(finding.gap.name())),
        ("degree", JsonValue::Float(finding.degree)),
        ("strength", JsonValue::str(finding.strength.name())),
    ];
    properties.extend(deadline_items(finding));
    properties.extend(decisions_item(finding));
    items.push(("properties", JsonValue::object(properties)));
    JsonValue::object(items)
}

/// 位置。行が無いか 0 なら、ファイルだけを指す。
fn location(at: &str) -> JsonValue {
    let numbered = at.rsplit_once(':').filter(|(_, line)| !line.is_empty() && line.chars().all(|c| c.is_ascii_digit()));
    let (file, line) = numbered.map_or((at, 0), |(file, line)| (file, line.parse::<i64>().unwrap_or(0)));
    let mut place = vec![("artifactLocation", JsonValue::object([("uri", JsonValue::str(file))]))];
    if line > 0 {
        place.push(("region", JsonValue::object([("startLine", JsonValue::Int(line))])));
    }
    JsonValue::object([("physicalLocation", JsonValue::object(place))])
}
