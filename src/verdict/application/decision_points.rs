//! 工程成果物の要判断事項を求める入口。

use super::impact::sources;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::decision_point::change::change_points;
use crate::verdict::domain::decision_point::cross_mention::add_cross_mentions;
use crate::verdict::domain::decision_point::feature::feature_points;
use crate::verdict::domain::decision_point::field::field_points;
use crate::verdict::domain::decision_point::model::model_points;
use crate::verdict::domain::decision_point::strategy::strategy_points;
use crate::verdict::domain::decision_point::verify::{VerifySources, verify_points};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::report::Report;

/// bundle の要判断事項。出す順に並べる。report は、同じ入力の判定の結果で、変更要求の影響範囲に使う（判定をやり直さない）。
/// 変更要求が仕様に無いか、影響範囲を求められなければ、その理由を返す。
pub fn decision_points(input: &JudgeInput, report: &Report, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String> {
    let spec = &input.spec;
    let mut points = match bundle.stage() {
        Stage::Field => field_points(spec, &input.observed.visual_files),
        Stage::Strategy => strategy_points(spec),
        Stage::Model => model_points(spec, &input.signoffs),
        Stage::Feature => feature_points(spec),
        Stage::Verify => {
            let (facts, left_findings) = (&input.observed.facts, &input.left_findings);
            verify_points(&VerifySources { spec, facts, receipt: input.receipt.as_ref(), left_findings })
        }
        // 原則は工程の順の外にあり、要判断事項を出さない（迷った点は原則の欄に書く）
        Stage::Principles => Vec::new(),
        Stage::Change => change_points(&sources(input, report), bundle.change())?,
    };
    add_cross_mentions(&mut points);
    Ok(points)
}
