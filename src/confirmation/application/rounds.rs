//! 確認の回数、前の工程をまとめる計画、見直しの提案に使う値を、案件の記録から求める。

use super::project::ConfirmedProject;
use crate::confirmation::domain::change_amount::{ChangeAmount, ConfirmedBundle, Contents};
use crate::confirmation::domain::fold_earlier::FoldEarlier;
use crate::confirmation::domain::restart_proposal::{CheckedLimit, Confirming, Limits};
use crate::confirmation::domain::round::{COUNTED_STAGES, Round, completed_at, is_counted, latest, rounds_used};
use crate::confirmation::domain::signoff::Signoff;
use crate::foundation::infrastructure::{files, git};
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};

impl ConfirmedProject<'_> {
    /// 工程成果物の、いちばん新しい確認の記録（審査か承認）。
    pub fn latest_signoff(&self, bundle: &BundleName) -> Option<Signoff> {
        latest(self.records.signoffs_of(bundle))
    }

    /// その工程に及ぶ見直しの回数。見直しの記録を読めなければ 0。
    fn epoch(&self, stage: Stage) -> i64 {
        self.records.restarts().unwrap_or_default().epoch(stage)
    }

    /// 前の見直しと、前の作業の終わりの後に、工程を確認した回数。数えない工程では 0。
    pub fn rounds_used(&self, stage: Stage) -> i64 {
        if !is_counted(stage) {
            return 0;
        }
        let completed = completed_at(&self.records.signoffs_of(&BundleName::of_stage(Stage::Verify)));
        rounds_used(self.latest_signoff(&BundleName::of_stage(stage)).as_ref(), self.epoch(stage), completed)
    }

    /// 自分の工程で確認するときの回数。数えない工程では None。
    pub fn next_round(&self, stage: Stage) -> Option<Round> {
        is_counted(stage).then(|| Round { number: self.rounds_used(stage) + 1, epoch: self.epoch(stage) })
    }

    /// 後の工程にまとめて記録するときの回数。前の回数のまま増やさず、まだ確認していなければ 1 にする。
    pub fn folded_round(&self, stage: Stage) -> Round {
        Round { number: self.rounds_used(stage).max(1), epoch: self.epoch(stage) }
    }

    /// 仕様にあるが、有効でない工程か。
    fn is_invalid(&self, stage: Stage) -> bool {
        let bundle = BundleName::of_stage(stage);
        bundle_names(&self.loaded.spec).contains(&bundle) && !self.is_valid(&bundle)
    }

    /// 直しの起点：いちばん前の、有効でない工程。すべて有効なら None。
    pub fn origin(&self) -> Option<Stage> {
        COUNTED_STAGES.into_iter().find(|stage| self.is_invalid(*stage))
    }

    /// 今の工程の確認にまとめる、前の工程（POL-0602-FOLD）。まとめられなければ、先に確認する工程を Err で返す。
    pub fn plan_fold(&self, stage: Stage) -> Result<Vec<Stage>, Stage> {
        if !is_counted(stage) {
            return Ok(vec![]);
        }
        let earlier = COUNTED_STAGES.into_iter().filter(|s| *s < stage && self.is_invalid(*s)).collect();
        FoldEarlier { rounds: Limits::of(&self.loaded.spec).rounds }.plan(earlier, &|stage| self.rounds_used(stage))
    }

    /// 見直しを提案する目安ごとに、今回の確認を調べる。変更要求では空。
    pub fn check_limits(&self, bundle: &BundleName, fold: &[Stage]) -> Vec<CheckedLimit> {
        let Some(round) = self.next_round(bundle.stage()) else { return vec![] };
        let stages: Vec<BundleName> = fold.iter().copied().map(BundleName::of_stage).chain([bundle.clone()]).collect();
        let confirming = Confirming { bundle, round: round.number, stages: &stages, amount: self.change_amount(&stages) };
        confirming.check(&Limits::of(&self.loaded.spec))
    }

    /// 前回の確認からの変更の量。どの工程成果物にも前回の記録が無ければ None。
    fn change_amount(&self, stages: &[BundleName]) -> Option<ChangeAmount> {
        let root = &self.loaded.root;
        let confirmed = |bundle: &BundleName| Some(ConfirmedBundle { record: self.latest_signoff(bundle)?, files: self.files_of(bundle) });
        let bundles: Vec<ConfirmedBundle> = stages.iter().filter_map(confirmed).collect();
        let current = |path: &str| String::from_utf8_lossy(&std::fs::read(files::join(root, path)).unwrap_or_default()).into_owned();
        let contents = Contents { current: &current, recorded: &|blob| git::blob_text(root, blob) };
        (!bundles.is_empty()).then(|| ChangeAmount::measure(&self.loaded.spec, &bundles, &contents))
    }
}
