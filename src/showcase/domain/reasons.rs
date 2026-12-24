//! 工程成果物の中の、理由を持つ要素と、共通の理由の内訳。

use super::materials::{SourceText, StageMaterial};
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::decision_point::common_reason::{CommonReason, ReasonClass};

/// 理由を持つ要素。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReasonedElement<'a> {
    /// 種類の名前（`要求`・`不変条件`・`方針`・`通しの約束`・`変換`）
    pub kind: &'static str,
    pub rationale: &'a str,
}

/// 工程成果物のファイルにある、理由を持つ要素。
pub fn reasoned_elements<'a>(spec: &'a Spec, files: &[SourceText]) -> Vec<ReasonedElement<'a>> {
    let has = |path: &str| files.iter().any(|file| file.path == path);
    let mut found: Vec<(&'static str, &'a str)> = vec![];
    for d in spec.features.iter().filter(|d| has(&d.path)) {
        found.extend(d.value.requirements.iter().map(|r| ("要求", r.rationale.as_str())));
    }
    for d in spec.models.iter().filter(|d| has(&d.path)) {
        found.extend(d.value.aggregates.iter().flat_map(|a| &a.invariants).map(|i| ("不変条件", i.rationale.as_str())));
        found.extend(d.value.policies.iter().map(|p| ("方針", p.rationale.as_str())));
    }
    for d in spec.flows.iter().filter(|d| has(&d.path)) {
        found.extend(d.value.end_to_end.iter().map(|e| ("通しの約束", e.rationale.as_str())));
    }
    if let Some(d) = spec.context_map.as_ref().filter(|d| has(&d.path)) {
        found.extend(d.value.relations.iter().flat_map(|r| &r.translations).map(|t| ("変換", t.rationale.as_str())));
    }
    found.into_iter().map(|(kind, rationale)| ReasonedElement { kind, rationale }).collect()
}

/// 工程成果物の、多くの要素に共通の理由。
pub fn common_reason(spec: &Spec, stage: &StageMaterial) -> Option<CommonReason> {
    CommonReason::find(reasoned_elements(spec, &stage.files).iter().map(|e| e.rationale))
}

/// 共通の理由と違う理由で決めたか。共通の理由が無ければ、理由のある要素はすべて違うものとする。
pub fn is_individual(common: Option<&CommonReason>, rationale: &str) -> bool {
    match common {
        Some(common) => common.classify(rationale) == ReasonClass::Different,
        None => !rationale.trim().is_empty(),
    }
}

/// 共通の理由で決めた要素の内訳（種類ごとの数と、補足のある数）を 1 文にする。
pub fn breakdown(elements: &[ReasonedElement], common: &CommonReason) -> String {
    let mut counts: Vec<(&str, usize)> = vec![];
    let mut supplemented = 0;
    for element in elements {
        match common.classify(element.rationale) {
            ReasonClass::Common => {}
            ReasonClass::Supplemented(_) => supplemented += 1,
            ReasonClass::Missing | ReasonClass::Different => continue,
        }
        match counts.iter_mut().find(|(kind, _)| *kind == element.kind) {
            Some((_, count)) => *count += 1,
            None => counts.push((element.kind, 1)),
        }
    }
    let total: usize = counts.iter().map(|(_, count)| count).sum();
    let kinds = counts.iter().map(|(kind, count)| format!("{kind} {count} 件")).collect::<Vec<_>>().join("・");
    let whole = if counts.len() == 1 { String::new() } else { format!("合わせて {total} 件。") };
    format!("{kinds}（{whole}そのうち {supplemented} 件は、共通の理由に、その要素だけの補足を追加しています）")
}
