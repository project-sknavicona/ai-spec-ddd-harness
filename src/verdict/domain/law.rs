//! 法則の一覧と、法則を実行する仕組み。法則は入力を読んで結果を返すだけで、観測事実を作らない。

use super::deferred::DeferredFinding;
use super::finding::Finding;
use super::input::JudgeInput;
use super::laws::{
    ac_test, blur, code_dependency, code_name, contract_version, detail, environment, external, external_fields, flow_matching, flow_through, form_problem, live_change,
    polestar, principle_unchecked, project_law, route_consistent, stale, state, threshold,
};
use crate::observation::domain::unobserved::Unobserved;

/// 法則の判定の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LawOutcome {
    pub findings: Vec<Finding>,
    /// 判定できなかったこと
    pub unobserved: Vec<Unobserved>,
    /// 判定の前提にしたこと
    pub assumptions: Vec<String>,
    /// 保留した指摘。未観測にも、同じものが 1 件ずつある
    pub deferred: Vec<DeferredFinding>,
}

impl LawOutcome {
    pub fn extend(&mut self, other: LawOutcome) {
        self.findings.extend(other.findings);
        self.unobserved.extend(other.unobserved);
        self.assumptions.extend(other.assumptions);
        self.deferred.extend(other.deferred);
    }

    /// 仮定を、まだ無ければ足す。
    pub fn assume_once(&mut self, assumption: &str) {
        if !self.assumptions.iter().any(|a| a == assumption) {
            self.assumptions.push(assumption.to_string());
        }
    }
}

/// 組み込みの法則 1 つ。
struct Law {
    id: &'static str,
    check: fn(&JudgeInput) -> LawOutcome,
}

const fn law(id: &'static str, check: fn(&JudgeInput) -> LawOutcome) -> Law {
    Law { id, check }
}

/// 組み込みの法則と、その判定。実行する順に並べる。未観測と仮定は、この順に結果に出る。
/// 短い説明は [`builtin_law`](crate::specification::domain::builtin_law) にある。
const LAWS: [Law; 32] = [
    law("SPEC-SCHEMA", form_problem::schema),
    law("SPEC-ID", form_problem::id),
    law("SPEC-RATIONALE", form_problem::rationale),
    law("FLOW-PAIR", flow_matching::pair),
    law("FLOW-UNTRANSLATED", flow_matching::untranslated),
    law("ROUTE-DECL", flow_matching::conflicting_translations),
    law("FLOW-THROUGH", flow_through::check),
    law("ROUTE-CONSISTENT", route_consistent::check),
    law("LAYER-DIRECTION", code_dependency::layer_direction),
    law("CONTEXT-BOUNDARY", code_dependency::context_boundary),
    law("MODEL-CODE-NAME", code_name::model),
    law("CARRIES-TYPE", code_dependency::carries_type),
    law("GLOSSARY-CODE-NAME", code_name::glossary),
    law("AC-TEST", ac_test::check),
    law("VISUAL-STALE", stale::visual),
    law("SIGNOFF-STALE", stale::signoff),
    law("PRINCIPLE-UNCHECKED", principle_unchecked::check),
    law("SPEC-LIVE-CHANGE", live_change::check),
    law("SPEC-BLUR", blur::check),
    law("CONTRACT-VERSION", contract_version::check),
    law("EXTERNAL-SNAPSHOT", external::snapshot),
    law("EXTERNAL-ACL-FIELDS", external_fields::check),
    law("EXTERNAL-PUBLISHED", external::published),
    law("EXTERNAL-REFRESH", external::refresh),
    law("ENV-ASSUMPTION", environment::assumption),
    law("ENV-DECLARED", environment::declared),
    law("STATE-UNDECLARED", state::undeclared),
    law("STATE-UNREACHABLE", state::unreachable),
    law("STATE-DEAD-END", state::dead_end),
    law("DETAIL-REF", detail::reference),
    law("DETAIL-STALE", detail::stale),
    law("THRESHOLD-CHANGE", threshold::check),
];

/// ほかの法則の指摘を読むので、案件の法則の後に実行する法則。
const POLESTAR_CLEAN: &str = "POLESTAR-CLEAN";

/// 検査範囲が選んでいなくても、必ず実行する法則（POL-0503-ALWAYS-ON）。
pub const ALWAYS_ON: [&str; 10] = [
    "SPEC-SCHEMA",
    "SPEC-ID",
    "SPEC-RATIONALE",
    "SIGNOFF-STALE",
    "PRINCIPLE-UNCHECKED",
    "EXTERNAL-SNAPSHOT",
    "EXTERNAL-ACL-FIELDS",
    "EXTERNAL-PUBLISHED",
    "EXTERNAL-REFRESH",
    "ENV-ASSUMPTION",
];

/// 検査範囲が選んだ法則と、必ず実行する法則を実行する。組み込みの法則、案件の法則、POLESTAR-CLEAN の順。
pub fn run_laws(input: &JudgeInput) -> LawOutcome {
    let selected = input.spec.selected_laws();
    let mut outcome = LawOutcome::default();
    for law in LAWS.iter().filter(|law| selected.contains(law.id) || ALWAYS_ON.contains(&law.id)) {
        outcome.extend((law.check)(input));
    }
    outcome.extend(project_law::check(input));
    if selected.contains(POLESTAR_CLEAN) {
        let findings = polestar::check(&input.spec, &outcome.findings);
        outcome.findings.extend(findings);
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::domain::builtin_law::builtin_ids;

    #[test]
    fn every_builtin_law_is_run_once() {
        let mut listed: Vec<&str> = LAWS.iter().map(|law| law.id).chain([POLESTAR_CLEAN]).collect();
        let mut known: Vec<&str> = builtin_ids().collect();
        listed.sort_unstable();
        known.sort_unstable();
        assert_eq!(listed, known);
        assert!(ALWAYS_ON.iter().all(|id| listed.contains(id)));
    }
}
