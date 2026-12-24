//! 起点の要素を変えたときに、見直し始める工程と、確認し直す工程成果物。
//! 要素がどのファイルにあるかだけで決め、変更の内容は見ない。

use std::collections::BTreeSet;

use super::ImpactSources;
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};
use crate::verdict::domain::confirmed::SignoffKind;
use crate::verdict::domain::step::{Step, file_of_element};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reconfirmation {
    /// 見直し始める工程：要素ごとの工程のうち、最も前のもの。どの要素の工程も決まらなければ None
    pub step: Option<Step>,
    /// 起点の要素ごとの工程。起点の順
    pub elements: Vec<(String, Option<Step>)>,
    /// 確認し直す工程成果物。工程の順
    pub bundles: Vec<ReconfirmedBundle>,
}

/// 確認し直す工程成果物。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconfirmedBundle {
    pub name: BundleName,
    pub kind: SignoffKind,
    pub reason: ReconfirmReason,
}

/// 確認し直す理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconfirmReason {
    /// 起点の要素があるファイルを含む
    HasOrigin,
    /// 前の工程を確認し直す
    AfterPrevious,
}

impl ReconfirmReason {
    pub fn text(self) -> &'static str {
        match self {
            ReconfirmReason::HasOrigin => "起点の要素があるファイルを含む",
            ReconfirmReason::AfterPrevious => "前の工程を確認し直すため",
        }
    }
}

impl Reconfirmation {
    pub fn of(sources: &ImpactSources, origin: &[String]) -> Reconfirmation {
        let spec = sources.spec;
        let mut changed: BTreeSet<&str> = BTreeSet::new();
        let mut elements = vec![];
        for element in origin {
            // 公開契約とほかの要素が同じ名前なら、両方のファイルを見て、前の工程にする
            let contract = spec.positions.of_contract(element).map(|at| at.file.as_str());
            let files = [file_of_element(spec, element), contract].into_iter().flatten();
            let placed: Vec<(&str, Step)> = files.filter_map(|file| Some((file, Step::of_file(file)?))).collect();
            changed.extend(placed.iter().map(|(file, _)| file));
            elements.push((element.clone(), placed.iter().map(|(_, step)| *step).min()));
        }
        Reconfirmation { step: elements.iter().filter_map(|(_, step)| *step).min(), elements, bundles: bundles(sources, &changed) }
    }
}

/// 変わるファイルを含む工程成果物と、その後の工程の工程成果物。審査と承認が失効する範囲と同じになる。
fn bundles(sources: &ImpactSources, changed: &BTreeSet<&str>) -> Vec<ReconfirmedBundle> {
    let mut again: Vec<ReconfirmedBundle> = vec![];
    for name in bundle_names(sources.spec).into_iter().filter(|name| name.stage() != Stage::Change) {
        let files = sources.bundles.iter().find(|b| b.name == name).map_or(&[][..], |b| &b.files);
        let reason = if files.iter().any(|file| changed.contains(file.as_str())) {
            ReconfirmReason::HasOrigin
        } else if again.iter().any(|b| Some(&b.name) == name.previous().as_ref()) {
            ReconfirmReason::AfterPrevious
        } else {
            continue;
        };
        // 確認の方法を受け取っていなければ、書いた人以外の確認が要る承認を示す
        let kind = sources.signoff_methods.iter().find(|m| m.bundle == name).map_or(SignoffKind::Approval, |m| m.kind);
        again.push(ReconfirmedBundle { name, kind, reason });
    }
    again
}
