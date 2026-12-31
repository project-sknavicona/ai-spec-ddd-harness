//! 方針 OneCollector（POL-0601-ONE-COLLECTOR）：案件から値を集めて、判定を呼ぶ。
//! 判定を呼ぶのは、sdh の中でここだけ。工程の制御と資料も、ここを通して判定の結果を受け取る（ADR-0003-JUDGE-INPUT）。
//! 合否や工程の規則は置かない。

use std::collections::BTreeSet;
use std::path::Path;

use super::judging::Judging;
use super::project::ConfirmedProject;
use crate::attestation::application::environments::environment_records;
use crate::attestation::application::old_links::OldLinks;
use crate::attestation::application::receipts::{acceptance_ids, current_receipt};
use crate::attestation::domain::current_receipt::ReceiptState;
use crate::foundation::infrastructure::git::{ExportError, export_tree};
use crate::observation::application::observe::observe;
use crate::observation::application::visual;
use crate::specification::application::bundles;
use crate::specification::application::details::details;
use crate::specification::application::load::{LoadedSpec, load};
use crate::specification::domain::bundle::{BundleName, bundle_names};
use crate::verdict::application::judge::judge;
use crate::verdict::application::{decision_points, impact};
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::deferred::DeferredFinding;
use crate::verdict::domain::environment_state::{EnvironmentState, environment_states};
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::impact::Impact;
use crate::verdict::domain::impact::origin::ImpactOrigin;
use crate::verdict::domain::input::{Baseline, JudgeInput, Observed, VisualFileCount};
use crate::verdict::domain::report::Report;

/// 値を集めて判定を呼ぶ処理。
#[derive(Debug, Clone)]
pub struct OneCollector {
    /// 実行している sdh のバージョン
    pub tool_version: String,
}

/// 判定に渡した値と、判定の結果。
#[derive(Debug, Clone)]
pub struct JudgedProject {
    pub input: JudgeInput,
    pub report: Report,
}

/// 比較の相手にするコミットの仕様と、その時点の指摘。
#[derive(Debug, Clone)]
pub struct JudgedBaseline {
    pub baseline: Baseline,
    /// そのコミットに仕様が無ければ空
    pub findings: Vec<Finding>,
    /// 保留した指摘。そのコミットに仕様が無ければ空
    pub deferred: Vec<DeferredFinding>,
}

impl OneCollector {
    pub fn new(tool_version: &str) -> OneCollector {
        OneCollector { tool_version: tool_version.to_string() }
    }

    /// 案件を判定する。基点とは比較しない。today は、`--today` で受け取った今日の日付。
    pub fn judged(&self, loaded: &LoadedSpec, today: Option<&str>) -> JudgedProject {
        JudgedProject::of(self.collect(loaded, today, None))
    }

    /// 案件を判定し、判定に使った古い受領証に結び付きを補う。要判断事項を、資料に出すものと同じ結び付きから求めるため。
    pub fn judged_with_links(&self, loaded: &LoadedSpec, links: &OldLinks) -> JudgedProject {
        let mut judged = self.judged(loaded, None);
        let state = judged.input.receipt.as_mut().map(|receipt| &mut receipt.state);
        if let Some(ReceiptState::Usable(found) | ReceiptState::Dirty(found)) = state {
            let facts = || judged.input.observed.facts.clone();
            links.fill(&loaded.root, &mut found.receipt, &acceptance_ids(&loaded.spec), facts);
        }
        judged
    }

    /// git のコミット reference を一時フォルダーに取り出し、今の案件と同じ処理で判定する。取り出せなければ、その理由。
    pub fn judged_baseline(&self, root: &Path, reference: &str, today: Option<&str>) -> Result<JudgedBaseline, String> {
        let tree = export_tree(root, reference).map_err(|e| match e {
            ExportError::Git(reason) => format!("基点 {reference} を git から取り出せません: {reason}"),
            ExportError::Other(reason) => reason,
        })?;
        let judged = load(tree.path()).ok().map(|loaded| self.judged(&loaded, today));
        let (spec, found) = judged.map(|j| (j.input.spec, (j.report.findings, j.report.deferred))).unzip();
        let (findings, deferred) = found.unwrap_or_default();
        Ok(JudgedBaseline { baseline: Baseline { commit: reference.to_string(), spec }, findings, deferred })
    }

    /// 基点の仕様も渡して案件を判定し、指摘を基点と比較する。
    pub fn compared(&self, loaded: &LoadedSpec, today: Option<&str>, base: JudgedBaseline) -> Report {
        let commit = base.baseline.commit.clone();
        JudgedProject::of(self.collect(loaded, today, Some(base.baseline))).report.compared_with(&commit, &base.findings, &base.deferred)
    }

    /// 要素を変えたときに影響を受ける仕様の要素。コードとテストは調べない。起点が決まらなければ、その理由。
    pub fn impacted_spec(&self, loaded: &LoadedSpec, element: &str) -> Result<BTreeSet<String>, String> {
        impact::impact_in_spec(&loaded.spec, ImpactOrigin::Element(element)).map(|impact| impact.spec.into_iter().collect())
    }

    /// 環境契約と環境の組ごとの状態。コードは調べない。
    pub fn environment_states(&self, loaded: &LoadedSpec, today: Option<&str>) -> Vec<EnvironmentState> {
        environment_states(&loaded.spec, &environment_records(&loaded.root, &loaded.spec), today)
    }

    /// ADR-0003-JUDGE-INPUT の表の値を集める。
    fn collect(&self, loaded: &LoadedSpec, today: Option<&str>, base: Option<Baseline>) -> JudgeInput {
        let project = ConfirmedProject::new(loaded);
        let seen = observe(loaded, &self.tool_version);
        let visual_files = visual::files(&loaded.root).into_iter().map(|file| VisualFileCount { path: file.path, entries: file.entries }).collect();
        JudgeInput {
            spec: loaded.spec.clone(),
            problems: loaded.all_problems(&self.tool_version),
            base,
            details: details(loaded),
            bundles: bundle_names(&loaded.spec).iter().filter_map(|name| bundles::collect(loaded, name).ok()).collect(),
            observed: Observed { facts: seen.facts, unobserved: seen.unobserved, tests_read: seen.tests_read, visual: seen.visual, visual_files },
            receipt: Some(current_receipt(&loaded.root)),
            environments: environment_records(&loaded.root, &loaded.spec),
            signoffs: project.signoff_states(),
            signoff_methods: project.signoff_methods(),
            confirmed_principles: project.confirmed_principles(),
            waivers: project.waiver_entries(),
            left_findings: project.left_findings(),
            today: today.map(str::to_string),
            tool_version: self.tool_version.clone(),
        }
    }
}

impl JudgedProject {
    fn of(input: JudgeInput) -> JudgedProject {
        JudgedProject { report: judge(&input), input }
    }

    /// 工程成果物の要判断事項。画面の番号は、この順に 1 から付ける。
    pub fn decision_points(&self, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String> {
        decision_points::decision_points(&self.input, &self.report, bundle)
    }

    /// 起点からの影響範囲。起点が決まらなければ、その理由。
    pub fn impact(&self, origin: ImpactOrigin) -> Result<Impact, String> {
        impact::impact(&self.input, &self.report, origin)
    }
}

impl Judging for OneCollector {
    fn report(&self, loaded: &LoadedSpec, today: Option<&str>) -> Report {
        self.judged(loaded, today).report
    }

    fn decision_points(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String> {
        self.judged(loaded, None).decision_points(bundle)
    }

    fn impact(&self, loaded: &LoadedSpec, report: &Report, change: &str) -> Result<Impact, String> {
        impact::impact(&self.collect(loaded, None, None), report, ImpactOrigin::Element(change))
    }
}
