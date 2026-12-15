//! 判定の結果を SARIF 2.1.0（静的解析の結果を交換する標準の形）で出す（04 の「SARIF での出力」）。
//! GitHub の code scanning などに、指摘をそのまま載せるため。中身は to_json と同じ結果から作り、判定は変えない。

use std::collections::BTreeMap;

use crate::gojson::{self, Value};
use crate::law;
use crate::report::{self, Finding, Result};
use crate::spec::Spec;

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";

/// SARIF で出す。spec は、案件だけの法則（laws.yaml）の題を引くのに使う（無ければ法則の ID だけを出す）。
pub fn to_sarif(r: &Result, spec: Option<&Spec>, tool_version: &str) -> String {
    gojson::encode_indent(&build(r, spec, tool_version))
}

fn build(r: &Result, spec: Option<&Spec>, tool_version: &str) -> Value {
    // 規則（法則）は、指摘に出たものだけを、ID の順に並べる
    let mut rule_ids: Vec<&str> = r.findings.iter().map(|f| f.law.as_str()).collect();
    rule_ids.sort();
    rule_ids.dedup();
    let index: BTreeMap<&str, usize> = rule_ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let rules: Vec<Value> = rule_ids.iter().map(|id| rule(id, spec)).collect();
    let results: Vec<Value> = r.findings.iter().map(|f| result(f, index[f.law.as_str()])).collect();

    let notes: Vec<Value> = r
        .unobserved
        .iter()
        .map(|u| {
            Value::Obj(vec![
                ("level".into(), Value::str("note")),
                ("message".into(), text(format!("未観測：{}（{}）", u.what, u.reason))),
            ])
        })
        .collect();
    let mut invocation = vec![("executionSuccessful".into(), Value::Bool(true))];
    if !notes.is_empty() {
        invocation.push(("toolExecutionNotifications".into(), Value::Arr(notes)));
    }

    let run = Value::Obj(vec![
        (
            "tool".into(),
            Value::Obj(vec![(
                "driver".into(),
                Value::Obj(vec![
                    ("name".into(), Value::str("sdh")),
                    ("version".into(), Value::str(tool_version)),
                    ("rules".into(), Value::Arr(rules)),
                ]),
            )]),
        ),
        ("invocations".into(), Value::Arr(vec![Value::Obj(invocation)])),
        ("results".into(), Value::Arr(results)),
        (
            "properties".into(),
            Value::Obj(vec![
                ("verdict".into(), Value::str(&r.verdict)),
                ("assumptions".into(), Value::strs(&r.assumptions)),
                ("non_claims".into(), Value::strs(&r.non_claims)),
            ]),
        ),
    ]);
    Value::Obj(vec![
        ("$schema".into(), Value::str(SCHEMA)),
        ("version".into(), Value::str("2.1.0")),
        ("runs".into(), Value::Arr(vec![run])),
    ])
}

fn text(s: impl Into<String>) -> Value {
    Value::Obj(vec![("text".into(), Value::str(s))])
}

/// 法則 1 本の説明。組み込みの法則は 03 の表の内容、案件だけの法則は laws.yaml の題。
fn rule(id: &str, spec: Option<&Spec>) -> Value {
    let title = law::builtin_title(id).map(str::to_string).or_else(|| {
        spec.and_then(|s| s.laws.as_ref()).and_then(|l| l.value.laws.iter().find(|x| x.id == id)).map(|x| x.title.clone())
    });
    let mut kv = vec![("id".into(), Value::str(id))];
    if let Some(t) = title {
        kv.push(("shortDescription".into(), text(t)));
    }
    Value::Obj(kv)
}

fn result(f: &Finding, rule_index: usize) -> Value {
    let level = if f.severity == report::SEVERITY_ERROR { "error" } else { "warning" };
    let mut msg = f.message.clone();
    if !f.question.is_empty() {
        msg.push_str(&format!("\n問い：{}", f.question));
    }
    for d in &f.decisions {
        msg.push_str(&format!("\n{}", report::decision_text(d)));
    }
    let mut kv = vec![
        ("ruleId".into(), Value::str(&f.law)),
        ("ruleIndex".into(), Value::Int(rule_index as i64)),
        ("level".into(), Value::str(level)),
        ("message".into(), text(msg)),
    ];
    let mut locs = f.trace.iter().filter_map(|t| location(t));
    if let Some(first) = locs.next() {
        kv.push(("locations".into(), Value::Arr(vec![first])));
    }
    let related: Vec<Value> = locs.collect();
    if !related.is_empty() {
        kv.push(("relatedLocations".into(), Value::Arr(related)));
    }
    if f.accepted {
        // 受け容れた警告（sdh accept）は、結果から消さずに、抑止済みとして出す
        kv.push((
            "suppressions".into(),
            Value::Arr(vec![Value::Obj(vec![("kind".into(), Value::str("external")), ("status".into(), Value::str("accepted"))])]),
        ));
    }
    let mut props = vec![
        ("gap".into(), Value::str(&f.gap)),
        ("degree".into(), Value::Float(f.degree)),
        ("strength".into(), Value::str(&f.strength)),
    ];
    if !f.accepted_until.is_empty() {
        props.push(("accepted_until".into(), Value::str(&f.accepted_until)));
    }
    if f.acceptance_expired {
        props.push(("acceptance_expired".into(), Value::Bool(true)));
    }
    if !f.decisions.is_empty() {
        props.push(("decisions".into(), Value::Arr(f.decisions.iter().map(report::decision_json).collect())));
    }
    kv.push(("properties".into(), Value::Obj(props)));
    Value::Obj(kv)
}

/// 位置（"file:line" か "file"）を SARIF の位置にする。行が無いか 0 なら、ファイルだけを指す。
fn location(t: &str) -> Option<Value> {
    if t.is_empty() {
        return None;
    }
    let (file, line) = split(t);
    let mut phys = vec![("artifactLocation".into(), Value::Obj(vec![("uri".into(), Value::str(file))]))];
    if line > 0 {
        phys.push(("region".into(), Value::Obj(vec![("startLine".into(), Value::Int(line))])));
    }
    Some(Value::Obj(vec![("physicalLocation".into(), Value::Obj(phys))]))
}

fn split(t: &str) -> (&str, i64) {
    if let Some(i) = t.rfind(':') {
        let rest = &t[i + 1..];
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return (&t[..i], rest.parse().unwrap_or(0));
        }
    }
    (t, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{DecisionRef, Rejected, Unobserved};

    fn finding(law: &str, sev: &str, trace: &[&str]) -> Finding {
        Finding {
            law: law.into(),
            gap: report::GAP_INNER.into(),
            severity: sev.into(),
            degree: 1.0,
            strength: report::STRENGTH_VERIFIED.into(),
            message: "m".into(),
            question: "q".into(),
            trace: trace.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn maps_findings_to_results() {
        let mut accepted = finding("SPEC-BLUR", report::SEVERITY_WARNING, &["spec/features/FEAT-0001.yaml:5"]);
        accepted.accepted = true;
        let mut with_adr = finding("LAW-0001", report::SEVERITY_ERROR, &["src/a.go:3", "spec/laws.yaml:2", "spec/flows/FLOW-0001.yaml"]);
        with_adr.decisions = vec![DecisionRef {
            id: "ADR-0001".into(),
            title: "直接呼ぶ".into(),
            at: "spec/decisions/ADR-0001.md:3".into(),
            rejected: vec![Rejected { option: "腐敗防止層".into(), reason: "遅い".into() }],
        }];
        let r = Result {
            verdict: report::VERDICT_FAIL.into(),
            findings: vec![with_adr, accepted],
            unobserved: vec![Unobserved { what: "x".into(), reason: "y".into() }],
            ..Default::default()
        };
        let v = build(&r, None, "9.9.9");
        let run = &v.get("runs").unwrap().as_arr().unwrap()[0];
        let rules = run.get("tool").unwrap().get("driver").unwrap().get("rules").unwrap().as_arr().unwrap();
        assert_eq!(rules.iter().map(|r| r.get("id").unwrap().as_str().unwrap()).collect::<Vec<_>>(), ["LAW-0001", "SPEC-BLUR"]);
        assert!(rules[1].get("shortDescription").is_some(), "組み込みの法則には説明を付けます");
        assert!(rules[0].get("shortDescription").is_none(), "laws.yaml が無ければ、案件の法則の説明は付けません");
        let res = run.get("results").unwrap().as_arr().unwrap();
        assert_eq!(res[0].get("level").unwrap().as_str(), Some("error"));
        let loc = &res[0].get("locations").unwrap().as_arr().unwrap()[0];
        let phys = loc.get("physicalLocation").unwrap();
        assert_eq!(phys.get("artifactLocation").unwrap().get("uri").unwrap().as_str(), Some("src/a.go"));
        assert_eq!(phys.get("region").unwrap().get("startLine"), Some(&Value::Int(3)));
        let rel = res[0].get("relatedLocations").unwrap().as_arr().unwrap();
        assert_eq!(rel.len(), 2);
        assert!(rel[1].get("physicalLocation").unwrap().get("region").is_none(), "行の無い位置は、ファイルだけを指します");
        let msg = res[0].get("message").unwrap().get("text").unwrap().as_str().unwrap();
        assert!(msg.contains("問い：q") && msg.contains("腐敗防止層（遅い）"), "{msg}");
        assert_eq!(res[1].get("level").unwrap().as_str(), Some("warning"));
        assert!(res[1].get("suppressions").is_some());
        let notes = run.get("invocations").unwrap().as_arr().unwrap()[0].get("toolExecutionNotifications").unwrap().as_arr().unwrap();
        assert_eq!(notes.len(), 1);
    }
}
