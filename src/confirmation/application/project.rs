//! 案件の、確認の状態：記録と今の内容を読み、工程成果物ごとの有効・失効・まだと、確認の方法を求める。

use crate::confirmation::domain::principle::{PrincipleFingerprint, principle_of_entry};
use crate::confirmation::domain::review::Review;
use crate::confirmation::domain::signoff::{Evaluated, RecordedFile, Signoff, Stale, Standing, choose_record, kind_of_stage};
use crate::confirmation::domain::solo::Method;
use crate::confirmation::infrastructure::record_files::RecordFiles;
use crate::specification::application::bundles;
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};
use crate::verdict::domain::confirmed::{LeftFinding, SignoffKind, SignoffMethod, SignoffState, WaiverEntries};

/// 読み込んだ仕様と、その案件の確認の記録。
/// 回数は `rounds`、委任は `delegation`、AI レビューは `review`、確認の手続きは `signing` のモジュールが、この型に足している。
pub struct ConfirmedProject<'a> {
    pub loaded: &'a LoadedSpec,
    pub records: RecordFiles,
}

impl<'a> ConfirmedProject<'a> {
    pub fn new(loaded: &'a LoadedSpec) -> ConfirmedProject<'a> {
        ConfirmedProject { loaded, records: RecordFiles::new(&loaded.root) }
    }

    /// 工程成果物に入るファイル。求められなければ空。
    pub fn files_of(&self, bundle: &BundleName) -> Vec<String> {
        bundles::collect(self.loaded, bundle).map(|b| b.files).unwrap_or_default()
    }

    /// 工程成果物の、今の内容のハッシュ値。属する受容があれば、最後に加える。
    pub fn snapshot(&self, bundle: &BundleName) -> Result<Vec<RecordedFile>, String> {
        // 原則の審査は、ファイル全体ではなく、原則ごとの文のハッシュ値を記録する
        if bundle.stage() == Stage::Principles {
            if self.loaded.spec.principles_unreadable {
                return Err("spec/principles.yaml を読めない".to_string());
            }
            return Ok(self.current_principles().iter().map(PrincipleFingerprint::recorded).collect());
        }
        let mut files: Vec<RecordedFile> = bundles::digests(self.loaded, bundle)?.into_iter().map(RecordedFile::from).collect();
        files.extend(self.records.waivers().ok().and_then(|waivers| waivers.digest_for(bundle)));
        if matches!(bundle.stage(), Stage::Feature | Stage::Verify) {
            files.extend(self.referenced_principle_entries());
        }
        Ok(files)
    }

    /// 工程成果物を確認する方法。
    pub fn method(&self, bundle: &BundleName) -> Method {
        if bundle.stage() == Stage::Principles {
            return Method::Examination;
        }
        let round = self.records.review(bundle).ok().flatten().map(|review: Review| review.round);
        Method::decide(&self.loaded.spec, bundle, &self.files_of(bundle), round)
    }

    /// 確認の状態。前の工程が有効でなければ、この工程も失効とする（INV-0601-SAME-CONTENT）。
    pub fn evaluate(&self, bundle: &BundleName) -> Evaluated {
        self.evaluate_in(bundle, false)
    }

    /// 原則の文の変更と削除を除いた確認の状態。成果物の書き込みの可否に使う（INV-0703-STAGE）。
    pub fn evaluate_ignoring_principles(&self, bundle: &BundleName) -> Evaluated {
        self.evaluate_in(bundle, true)
    }

    fn evaluate_in(&self, bundle: &BundleName, ignores_principles: bool) -> Evaluated {
        if bundle.stage() == Stage::Principles {
            return self.evaluate_principles();
        }
        if kind_of_stage(bundle.stage()) == SignoffKind::Examination {
            return self.evaluate_record(SignoffKind::Examination, bundle, ignores_principles);
        }
        // ID の空の変更要求（形の誤りとして出る）には、記録を作れない
        if bundle.stage() == Stage::Change && bundle.change().is_empty() {
            return Evaluated { kind: SignoffKind::Approval, standing: Standing::Missing, record: None };
        }
        let approval = self.evaluate_record(SignoffKind::Approval, bundle, ignores_principles);
        if approval.is_valid() {
            return approval;
        }
        match self.method(bundle) {
            Method::Examination | Method::Approval => approval,
            Method::Solo => choose_record(approval, self.evaluate_record(SignoffKind::Examination, bundle, ignores_principles), None),
            Method::ApprovalNeeded(reasons) => choose_record(approval, self.evaluate_record(SignoffKind::Examination, bundle, ignores_principles), Some(&reasons)),
        }
    }

    pub fn is_valid(&self, bundle: &BundleName) -> bool {
        self.evaluate(bundle).is_valid()
    }

    /// 審査か承認の一方の記録だけで、状態を求める。
    fn evaluate_record(&self, kind: SignoffKind, bundle: &BundleName, ignores_principles: bool) -> Evaluated {
        match self.records.signoff(kind, bundle) {
            Ok(Some(record)) => {
                let standing = self.stale_reason_in(bundle, &record, ignores_principles).map_or(Standing::Valid, Standing::Stale);
                Evaluated { kind, standing, record: Some(record) }
            }
            Ok(None) => Evaluated { kind, standing: Standing::Missing, record: None },
            Err(reason) => Evaluated { kind, standing: Standing::Stale(Stale::because(reason)), record: None },
        }
    }

    /// 案件が求める最低のバージョンより古い sdh で記録したので、失効しているか。
    pub(super) fn outdated(&self, record: &Signoff) -> Option<Stale> {
        let min = &self.loaded.spec.harness.as_ref()?.value.min_tool_version;
        let is_older = record.is_older_than(min);
        is_older.then(|| Stale::because(format!("min_tool_version {min} より古い sdh コマンド（{}）での記録", record.tool_version)))
    }

    /// 記録が失効した理由。有効なら None。
    pub(super) fn stale_reason(&self, bundle: &BundleName, record: &Signoff) -> Option<Stale> {
        self.stale_reason_in(bundle, record, false)
    }

    fn stale_reason_in(&self, bundle: &BundleName, record: &Signoff, ignores_principles: bool) -> Option<Stale> {
        if bundle.stage() == Stage::Principles {
            return self.principle_record_reason(record);
        }
        if let Some(outdated) = self.outdated(record) {
            return Some(outdated);
        }
        let mut changed = match self.snapshot(bundle) {
            Ok(current) => record.changed_files(&current),
            Err(reason) => return Some(Stale::because(reason)),
        };
        if ignores_principles {
            changed.retain(|path| principle_of_entry(path).is_none());
        }
        if !changed.is_empty() {
            let principles: Vec<&str> = changed.iter().filter_map(|path| principle_of_entry(path)).collect();
            let is_rewritten = |path: &String| record.files.iter().any(|f| f.path == *path && self.is_rewritten(f));
            if changed.iter().all(is_rewritten) {
                let reason = format!("参照する原則の文を直したか、原則を削除した：{}", principles.join("・"));
                return Some(Stale { reason, changed });
            }
            return Some(Stale::by_changes(changed));
        }
        // 読めない間に記録し直すと、記録にも今の内容にも原則の項目が無く、有効になるため（REQ-0X9RWDCN-06-STALE）
        if !ignores_principles && self.is_unreadable_for(bundle) {
            return Some(Stale::because("spec/principles.yaml を読めない"));
        }
        let previous = bundle.previous()?;
        let state = self.evaluate_in(&previous, ignores_principles);
        (!state.is_valid()).then(|| Stale::by_previous(&previous, state.kind))
    }

    /// 原則を参照する機能仕様と検証で、spec/principles.yaml を読めないか。
    fn is_unreadable_for(&self, bundle: &BundleName) -> bool {
        let requirements = self.loaded.spec.features.iter().flat_map(|f| &f.value.requirements);
        matches!(bundle.stage(), Stage::Feature | Stage::Verify)
            && self.loaded.spec.principles_unreadable
            && requirements.into_iter().any(|r| !r.principles.is_empty())
    }

    /// 判定に渡す「確認の状態」。工程の順。
    pub fn signoff_states(&self) -> Vec<SignoffState> {
        bundle_names(&self.loaded.spec).iter().map(|bundle| self.evaluate(bundle).to_state(bundle)).collect()
    }

    /// 判定に渡す「確認の方法」。工程の順。
    pub fn signoff_methods(&self) -> Vec<SignoffMethod> {
        bundle_names(&self.loaded.spec).into_iter().map(|bundle| SignoffMethod { kind: self.method(&bundle).kind(), bundle }).collect()
    }

    /// 判定に渡す「受容」。記録を読めなければ、その理由。
    pub fn waiver_entries(&self) -> WaiverEntries {
        self.records.waivers().map(|records| records.waivers.iter().map(|w| w.to_entry()).collect())
    }

    /// 判定に渡す「残した指摘」：実装と検証の AI レビューの指摘。記録が無いか読めなければ空。
    pub fn left_findings(&self) -> Vec<LeftFinding> {
        let verify = BundleName::of_stage(Stage::Verify);
        self.records.review(&verify).ok().flatten().map(|review| review.left_findings(&verify)).unwrap_or_default()
    }
}
