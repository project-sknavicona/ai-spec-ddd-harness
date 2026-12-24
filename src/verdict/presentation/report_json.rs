//! 判定の結果の JSON。項目の名前と順は、CI と AI が読む約束なので変えない。

use crate::foundation::domain::json::{JsonValue, ToJson, pretty};
use crate::observation::domain::unobserved::Unobserved;
use crate::verdict::domain::comparison::{Comparison, Interference};
use crate::verdict::domain::finding::{DecisionRef, Finding};
use crate::verdict::domain::report::{FieldInfo, Report};

/// `sdh check --format json` の出力。
pub fn json(report: &Report) -> String {
    pretty(&report.to_json())
}

impl ToJson for Report {
    fn to_json(&self) -> JsonValue {
        let mut items = vec![
            ("verdict", JsonValue::str(self.verdict.name())),
            ("field", self.field.to_json()),
            ("findings", self.findings.to_json()),
            ("unobserved", JsonValue::Array(self.unobserved.iter().map(unobserved_json).collect())),
            ("assumptions", JsonValue::strs(&self.assumptions)),
            ("non_claims", JsonValue::strs(&self.non_claims)),
        ];
        items.extend(self.comparison.as_ref().map(|c| ("comparison", c.to_json())));
        JsonValue::object(items)
    }
}

fn unobserved_json(unobserved: &Unobserved) -> JsonValue {
    JsonValue::object([("what", JsonValue::str(&unobserved.what)), ("reason", JsonValue::str(&unobserved.reason))])
}

impl ToJson for FieldInfo {
    fn to_json(&self) -> JsonValue {
        JsonValue::object([
            ("examined", JsonValue::Bool(self.examined)),
            ("approved", JsonValue::Bool(self.approved)),
            ("digest", JsonValue::str(&self.digest)),
            ("contexts", JsonValue::strs(&self.contexts)),
        ])
    }
}

/// 反例・受容・設計判断の項目は、あるときだけ出す。
impl ToJson for Finding {
    fn to_json(&self) -> JsonValue {
        let mut items = vec![
            ("law", JsonValue::str(&self.law)),
            ("gap", JsonValue::str(self.gap.name())),
            ("severity", JsonValue::str(self.severity.name())),
            ("degree", JsonValue::Float(self.degree)),
            ("strength", JsonValue::str(self.strength.name())),
            ("message", JsonValue::str(&self.message)),
            ("question", JsonValue::str(&self.question)),
        ];
        items.extend(self.counterexample.clone().map(|c| ("counterexample", c)));
        items.push(("facts", JsonValue::Array(self.facts.iter().map(|id| JsonValue::str(id.as_str())).collect())));
        items.push(("trace", JsonValue::strs(&self.trace)));
        if self.is_accepted() {
            items.push(("accepted", JsonValue::Bool(true)));
        }
        items.extend(deadline_items(self));
        items.extend(decisions_item(self));
        JsonValue::object(items)
    }
}

/// 受容の期限と、期限を過ぎたこと。期限の無い受容では空。
pub(super) fn deadline_items(finding: &Finding) -> Vec<(&'static str, JsonValue)> {
    let mut items = vec![];
    if let Some(waiver) = &finding.waiver {
        if !waiver.until.is_empty() {
            items.push(("accepted_until", JsonValue::str(&waiver.until)));
        }
        if waiver.expired {
            items.push(("acceptance_expired", JsonValue::Bool(true)));
        }
    }
    items
}

/// 関わる設計判断。無ければ None。
pub(super) fn decisions_item(finding: &Finding) -> Option<(&'static str, JsonValue)> {
    (!finding.decisions.is_empty()).then(|| ("decisions", finding.decisions.to_json()))
}

impl ToJson for DecisionRef {
    fn to_json(&self) -> JsonValue {
        let rejected = |(option, reason): &(String, String)| JsonValue::object([("option", JsonValue::str(option)), ("reason", JsonValue::str(reason))]);
        JsonValue::object([
            ("id", JsonValue::str(&self.id)),
            ("title", JsonValue::str(&self.title)),
            ("at", JsonValue::str(&self.at)),
            ("rejected", JsonValue::Array(self.rejected.iter().map(rejected).collect())),
        ])
    }
}

impl ToJson for Comparison {
    fn to_json(&self) -> JsonValue {
        JsonValue::object([
            ("base", JsonValue::str(&self.base)),
            ("resolved", self.resolved.to_json()),
            ("new", self.new.to_json()),
            ("continued", self.continued.to_json()),
            ("interference", self.interference.to_json()),
        ])
    }
}

impl ToJson for Interference {
    fn to_json(&self) -> JsonValue {
        JsonValue::object([
            ("resolved", JsonValue::str(&self.resolved)),
            ("new", JsonValue::str(&self.new)),
            ("shared_facts", JsonValue::Array(self.shared_facts.iter().map(|id| JsonValue::str(id.as_str())).collect())),
        ])
    }
}
