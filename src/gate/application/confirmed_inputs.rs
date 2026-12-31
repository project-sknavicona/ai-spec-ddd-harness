//! 審査・承認と判定の結果を、confirmation から受け取り、フックの判定に使う形に直す。

use std::collections::BTreeMap;
use std::path::Path;

use crate::confirmation::application::merging::merge_outcome;
use crate::confirmation::application::one_collector::OneCollector;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::domain::record_merge::{MergedRecord, UnreadableSide};
use crate::confirmation::domain::restart_proposal::Limits;
use crate::gate::application::gate_inputs::{GateInputs, MergedContent};
use crate::gate::domain::stage_order::ConfirmedStages;
use crate::specification::application::load::{LoadedSpec, load};
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::SignoffState;
use crate::verdict::domain::finding::Finding;

/// 案件の、確認の状態と回数。
struct Stages<'a>(ConfirmedProject<'a>);

impl ConfirmedStages for Stages<'_> {
    fn state(&self, bundle: &BundleName) -> SignoffState {
        // 原則の文の変更と削除だけで失効した確認は、書き込みの可否では有効と扱う
        self.0.evaluate_ignoring_principles(bundle).to_state(bundle)
    }

    fn has_record(&self, bundle: &BundleName) -> bool {
        self.0.latest_signoff(bundle).is_some()
    }

    fn rounds_used(&self, stage: Stage) -> i64 {
        self.0.rounds_used(stage)
    }

    fn round_limit(&self) -> i64 {
        Limits::of(&self.0.loaded.spec).rounds
    }
}

/// 作業の終わりに、新たに生じたかを調べるときの基点。最後のコミット
const LAST_COMMIT: &str = "HEAD";

impl GateInputs for OneCollector {
    fn confirmed<'s>(&'s self, loaded: &'s LoadedSpec) -> Box<dyn ConfirmedStages + 's> {
        Box::new(Stages(ConfirmedProject::new(loaded)))
    }

    fn is_panel_record(&self, loaded: &LoadedSpec, path: &str) -> bool {
        ConfirmedProject::new(loaded).is_panel_record(path)
    }

    fn unreadable_record(&self, loaded: &LoadedSpec, path: &str) -> Option<String> {
        ConfirmedProject::new(loaded).unreadable_record(path)
    }

    fn merged_records(&self, root: &Path) -> Option<BTreeMap<String, MergedContent>> {
        let content = |merged: Result<MergedRecord, Vec<UnreadableSide>>| match merged {
            Ok(merged) => MergedContent::Decided(merged.blob),
            Err(unreadable) => MergedContent::Undecided(unreadable.iter().map(UnreadableSide::text).collect::<Vec<_>>().join("、")),
        };
        Some(merge_outcome(root)?.ok()?.into_iter().map(|(path, merged)| (path, content(merged))).collect())
    }

    fn new_findings(&self, root: &Path) -> Option<Vec<Finding>> {
        let base = self.judged_baseline(root, LAST_COMMIT, None).ok()?;
        Some(self.compared(&load(root).ok()?, None, base).new_only().findings)
    }
}
