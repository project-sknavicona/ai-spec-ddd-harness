//! 判定の結果と、審査・承認・レビューの記録を、confirmation から受け取り、資料の型に直す。

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use crate::attestation::application::old_links::OldLinks;
use crate::attestation::application::receipts::acceptance_ids;
use crate::attestation::domain::receipt::Receipt;
use crate::confirmation::application::one_collector::{JudgedProject, OneCollector};
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::domain::resolution::Resolution;
use crate::confirmation::domain::review::{ReviewFinding, ReviewerResult};
use crate::showcase::application::explain::Confirmations;
use crate::showcase::application::viewed_project::ExplainInputs;
use crate::showcase::domain::materials::{PastResolution, RecordedFile, RemainingFinding, ReviewRecord, ReviewerFindings, Signoff, SignoffRecord};
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};
use crate::specification::domain::content_digest::ContentDigest;
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::impact::origin::ImpactOrigin;
use crate::verdict::domain::impact::{Impact, ImpactSources};

/// 1 回の要求で使う、判定の結果。
pub struct JudgedInputs {
    collector: OneCollector,
    /// 古い受領証の結び付き。要求をまたいで使う
    links: OldLinks,
    /// 案件のルートごとの結果。工程成果物ごとに判定し直さない
    judged: RefCell<BTreeMap<PathBuf, Rc<JudgedProject>>>,
}

impl JudgedInputs {
    pub fn new(collector: OneCollector, links: OldLinks) -> JudgedInputs {
        JudgedInputs { collector, links, judged: RefCell::default() }
    }

    fn judged(&self, loaded: &LoadedSpec) -> Rc<JudgedProject> {
        let mut judged = self.judged.borrow_mut();
        judged.entry(loaded.root.clone()).or_insert_with(|| Rc::new(self.collector.judged_with_links(loaded, &self.links))).clone()
    }
}

impl Confirmations for JudgedInputs {
    fn signoffs(&self, loaded: &LoadedSpec) -> Vec<Signoff> {
        let project = ConfirmedProject::new(loaded);
        bundle_names(&loaded.spec).iter().map(|name| signoff(&project, name)).collect()
    }

    fn is_delegated(&self, loaded: &LoadedSpec) -> bool {
        ConfirmedProject::new(loaded).active_delegation().is_some()
    }

    fn decision_points(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String> {
        self.judged(loaded).decision_points(bundle)
    }

    fn resolutions(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Vec<PastResolution> {
        // 読めない記録は、sdh check が誤りとして出す
        let records = ConfirmedProject::new(loaded).records.resolutions(bundle).unwrap_or_default();
        records.entries.into_iter().map(past_resolution).collect()
    }

    fn review(&self, loaded: &LoadedSpec) -> Option<ReviewRecord> {
        let review = ConfirmedProject::new(loaded).records.review(&BundleName::of_stage(Stage::Verify)).ok()??;
        Some(ReviewRecord { round: review.round, at: review.at, reviewers: review.reviews.into_iter().map(reviewer_findings).collect() })
    }

    fn fill_links(&self, loaded: &LoadedSpec, receipt: &mut Receipt) {
        self.links.fill(&loaded.root, receipt, &acceptance_ids(&loaded.spec), || self.judged(loaded).input.observed.facts.clone());
    }
}

impl ExplainInputs for JudgedInputs {
    fn impacted(&self, loaded: &LoadedSpec, change: &str) -> BTreeSet<String> {
        // デモを並べるストーリーを決めるだけなので、コードとテストは調べない
        let sources = ImpactSources { spec: &loaded.spec, facts: &[], unobserved: &[], bundles: &[], signoff_methods: &[] };
        Impact::trace(&sources, ImpactOrigin::Element(change)).map(|impact| impact.spec.into_iter().collect()).unwrap_or_default()
    }
}

fn signoff(project: &ConfirmedProject, name: &BundleName) -> Signoff {
    let evaluated = project.evaluate(name);
    let record = evaluated.record.as_ref().map(|record| SignoffRecord {
        kind: record.signoff_kind(),
        by: record.by.clone(),
        at: record.at.clone(),
        files: record.files.iter().map(|file| RecordedFile { path: file.path.clone(), digest: ContentDigest::written(&file.blob) }).collect(),
    });
    Signoff { state: evaluated.to_state(name), record }
}

fn past_resolution(resolution: Resolution) -> PastResolution {
    PastResolution { fixed: !resolution.is_accepted(), key: resolution.key, note: resolution.note, by: resolution.by, at: resolution.at }
}

fn reviewer_findings(result: ReviewerResult) -> ReviewerFindings {
    let finding = |f: ReviewFinding| RemainingFinding { summary: f.summary, at: f.at, answer: f.resolution, reason: f.reason };
    ReviewerFindings { reviewer: result.reviewer, findings: result.findings.into_iter().map(finding).collect() }
}
