//! 確認のコマンドが、判定（verdict）の結果を受け取る口。
//! 値を集めて判定を呼ぶ処理は 1 つだけに置く（POL-0601-ONE-COLLECTOR）ので、ここでは受け取る形だけを決める。

use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::bundle::BundleName;
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::impact::Impact;
use crate::verdict::domain::report::Report;

/// 判定の結果・要判断事項・影響範囲を求める手段。
pub trait Judging {
    /// 案件を判定した結果。基点とは比較しない。today は、`--today` で受け取った今日の日付。
    fn report(&self, loaded: &LoadedSpec, today: Option<&str>) -> Report;

    /// 工程成果物の要判断事項。画面の番号は、この順に 1 から付ける。求められなければ、その理由。
    fn decision_points(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String>;

    /// 変更要求 change の影響範囲。report は、同じ案件を判定した結果。求められなければ、その理由。
    fn impact(&self, loaded: &LoadedSpec, report: &Report, change: &str) -> Result<Impact, String>;
}
