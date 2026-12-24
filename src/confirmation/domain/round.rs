//! 確認の回数：見直しと、前の作業の終わりの後に、工程を確認した回数（INV-0618-RESET）。

use chrono::{DateTime, FixedOffset};

use super::signoff::Signoff;
use crate::specification::domain::bundle::Stage;

/// 回数を数える工程。順のとおり。変更要求は、本番で動き始めた後の変更なので数えない。
pub const COUNTED_STAGES: [Stage; 5] = [Stage::Field, Stage::Strategy, Stage::Model, Stage::Feature, Stage::Verify];

pub fn is_counted(stage: Stage) -> bool {
    COUNTED_STAGES.contains(&stage)
}

/// 記録に書く、確認の回数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Round {
    /// 見直しの後、何回目の確認か
    pub number: i64,
    /// その工程に及ぶ見直しの回数
    pub epoch: i64,
}

/// いちばん新しい確認の記録。見直しの回数・日時・回数の順に比較する。
/// 作業が終わると回数は 1 に戻るので、回数より先に日時を比較する。
pub fn latest(records: impl IntoIterator<Item = Signoff>) -> Option<Signoff> {
    records.into_iter().max_by_key(|r| (r.epoch, r.time(), r.round))
}

/// 前の作業の終わり：実装と検証の確認の記録のうち、いちばん新しい日時。
pub fn completed_at(verify_records: &[Signoff]) -> Option<DateTime<FixedOffset>> {
    verify_records.iter().filter_map(Signoff::time).max()
}

/// 確認した回数。まとめて確認した記録は、前の回数のままなので、増えない。
/// epoch は、今、その工程に及ぶ見直しの回数。
pub fn rounds_used(latest: Option<&Signoff>, epoch: i64, completed: Option<DateTime<FixedOffset>>) -> i64 {
    match latest {
        Some(record) if record.epoch == epoch => {
            let before_completion = completed.is_some_and(|end| record.time().is_none_or(|at| at <= end));
            // 回数の無い前の版の記録は、1 回と数える
            if before_completion { 0 } else { record.round.max(1) }
        }
        _ => 0,
    }
}
