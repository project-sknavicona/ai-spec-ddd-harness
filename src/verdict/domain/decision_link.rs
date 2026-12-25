//! 指摘に、関わる設計判断（ADR）を添える。
//!
//! ADR の relates_to は、法則の ID と、それ以外（要素の ID・名前とコンテキストの名前）に分けて使う。
//! 両方を書いた ADR は、法則も要素も当てはまるときだけ添える。片方だけなら、その片方が当てはまれば添える。

use std::collections::{BTreeMap, BTreeSet};

use super::finding::{DecisionRef, Finding};
use crate::observation::domain::fact::{Fact, FactId};
use crate::specification::domain::builtin_law::is_builtin;
use crate::specification::domain::change::Decision;
use crate::specification::domain::document::Document;
use crate::specification::domain::spec::Spec;

/// 観測事実の値のうち、コンテキストの名前が入る項目。
const CONTEXT_KEYS: [&str; 3] = ["context", "from_context", "to_context"];

/// 指摘ごとに、関わる設計判断を添える。指摘の要素は、根拠の観測事実のコンテキストと、位置にある仕様の要素から求める。
pub fn link_decisions(spec: &Spec, facts: &[Fact], findings: &mut [Finding]) {
    if spec.decisions.is_empty() {
        return;
    }
    let facts: BTreeMap<&FactId, &Fact> = facts.iter().map(|f| (f.id(), f)).collect();
    let elements_at = elements_by_place(spec);
    for finding in findings {
        let contexts = finding.facts.iter().filter_map(|id| facts.get(id)).flat_map(|f| CONTEXT_KEYS.map(|key| f.text(key))).filter(|c| !c.is_empty());
        let placed = finding.trace.iter().filter_map(|at| elements_at.get(at)).flatten().copied();
        let elements: BTreeSet<&str> = contexts.chain(placed).collect();
        let laws = BTreeSet::from([finding.law.as_str()]);
        finding.decisions = spec.decisions.iter().filter(|d| relates(spec, &d.value, &laws, &elements)).map(|d| decision_ref(spec, d)).collect();
    }
}

/// 設計判断が、法則と要素の集まりに関わるか。relates_to が空なら、何にも関わらない。
pub fn relates(spec: &Spec, decision: &Decision, laws: &BTreeSet<&str>, elements: &BTreeSet<&str>) -> bool {
    let is_law = |id: &str| is_builtin(id) || spec.laws.iter().any(|doc| doc.value.laws.iter().any(|law| law.id == id));
    let (law_ids, element_ids): (Vec<&str>, Vec<&str>) = decision.relates_to.iter().map(String::as_str).partition(|id| is_law(id));
    let matches = |wanted: &[&str], found: &BTreeSet<&str>| wanted.is_empty() || wanted.iter().any(|id| found.contains(id));
    !decision.relates_to.is_empty() && matches(&law_ids, laws) && matches(&element_ids, elements)
}

/// 指摘や約束に添える形にする。
pub fn decision_ref(spec: &Spec, decision: &Document<Decision>) -> DecisionRef {
    let Document { path, value, .. } = decision;
    DecisionRef {
        id: value.id.clone(),
        title: value.title.clone(),
        at: spec.position_of_id(&value.id, path).to_string(),
        rejected: value.rejected.iter().map(|r| (r.option.clone(), r.reason.clone())).collect(),
    }
}

/// 位置ごとの、そこに書いてある要素の ID と名前。
fn elements_by_place(spec: &Spec) -> BTreeMap<String, Vec<&str>> {
    let mut out: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let ids = spec.positions.ids().filter_map(|(id, at)| Some((id, at.first()?)));
    for (element, at) in ids.chain(spec.positions.names()) {
        out.entry(at.to_string()).or_default().push(element);
    }
    out
}
