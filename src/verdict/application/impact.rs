//! 影響範囲を求める入口。

use crate::specification::domain::spec::Spec;
use crate::verdict::domain::impact::origin::ImpactOrigin;
use crate::verdict::domain::impact::{Impact, ImpactSources};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::report::Report;

/// 影響範囲。report は、同じ入力の判定の結果（未観測を、たどれない部分に入れる）。
/// 起点が決まらなければ、その理由を返す。
pub fn impact(input: &JudgeInput, report: &Report, origin: ImpactOrigin) -> Result<Impact, String> {
    Impact::trace(&sources(input, report), origin)
}

/// 仕様だけからたどる影響範囲。コードとテストを調べないので、判定の結果は要らない。
pub fn impact_in_spec(spec: &Spec, origin: ImpactOrigin) -> Result<Impact, String> {
    Impact::trace(&ImpactSources { spec, facts: &[], unobserved: &[], deferred: &[], bundles: &[], signoff_methods: &[] }, origin)
}

pub(super) fn sources<'a>(input: &'a JudgeInput, report: &'a Report) -> ImpactSources<'a> {
    ImpactSources {
        spec: &input.spec,
        facts: &input.observed.facts,
        unobserved: &report.unobserved,
        deferred: &report.deferred,
        bundles: &input.bundles,
        signoff_methods: &input.signoff_methods,
    }
}
