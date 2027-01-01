//! 方針 StatusReads：工程の状態を、記録と仕様から毎回求める。別のファイルに保存しない。

use crate::confirmation::application::completing::{Completion, NotCompletable};
use crate::confirmation::application::principles::PrincipleBlock;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::domain::delegation::{Delegation, DelegationRecords, DelegationState, Work};
use crate::confirmation::domain::panel::PANEL_BY;
use crate::confirmation::domain::restart_proposal::Limits;
use crate::confirmation::domain::round::is_counted;
use crate::confirmation::domain::signoff::{Evaluated, Standing};
use crate::confirmation::domain::solo::{Method, corrections_in, policy};
use crate::foundation::infrastructure::{files, git};
use crate::showcase::application::demo_problems::demo_problems;
use crate::showcase::application::explain::tracked_audio;
use crate::showcase::domain::demo_place::{OLD_PRODUCT_SCRIPT, PRODUCT_SCRIPT, change_script, story_script};
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};
use crate::specification::domain::record_place::{APPROVALS_DIR, EXAMINATIONS_DIR};
use crate::verdict::domain::confirmed::SignoffKind;

type PrincipleId = crate::specification::domain::principle::PrincipleId;

/// 工程成果物 principles の状態。
pub struct PrinciplesStatus {
    pub bundle: BundleName,
    pub confirmed: Evaluated,
    /// まだ確定していない新しい原則
    pub candidates: Vec<PrincipleId>,
}

/// 案件の、工程の状態。
pub struct StatusReads<'a> {
    pub loaded: &'a LoadedSpec,
    /// 工程成果物ごとの状態。工程の順で、変更要求はその後
    pub bundles: Vec<BundleStatus>,
    project: ConfirmedProject<'a>,
}

/// 工程成果物 1 つの状態。
pub struct BundleStatus {
    pub bundle: BundleName,
    pub confirmed: Evaluated,
    /// 見直しの後に確認した回数。回数を数えない変更要求では None
    pub rounds: Option<i64>,
    /// 審査で通してよいかの条件が案件にあるときの、確認の方法。承認の工程でなければ None
    solo: Option<Method>,
}

/// 審査・承認の任せ方。
pub enum Entrusted {
    /// 人が、そのつど確認する
    ToPerson,
    /// 人が確認する。前の委任は使い終わった
    ToPersonAfter(Delegation),
    /// AI の合議に任されている。last は最後の工程成果物。印の無い委任は、確認すると使い終わる
    ToPanel { delegation: Delegation, last: Option<BundleName> },
    /// AI の合議に任されていて、人の承諾を待っている
    Awaiting { delegation: Delegation, deadline: String },
    /// 人が確認する。承諾されないまま期限が過ぎた
    Expired { delegation: Delegation, deadline: String },
    /// 人が確認する。前の委任の作業は承諾した
    ToPersonAfterAccepted(Delegation),
}

impl Entrusted {
    /// AI の合議で確認するか。
    pub fn is_to_panel(&self) -> bool {
        matches!(self, Entrusted::ToPanel { .. } | Entrusted::Awaiting { .. })
    }
}

/// 終わっていない、承諾で終わる作業。
pub struct OpenWorks {
    /// 実行した人が次に承諾する作業と、承諾できるか
    pub own: Option<(Work, Result<Completion, NotCompletable>)>,
    /// ほかの人の承諾を待っている作業
    pub others: Vec<Work>,
    /// 実行した人が任せたままで、より新しい別の作業の委任があるために、合議に使えない作業
    pub left_behind: Vec<Work>,
    /// 別の作業を任せ直す前に、片付ける委任
    pub blocking: Option<Blocking>,
}

/// 別の作業を任せ直す前に、片付ける、いちばん新しい委任。
pub enum Blocking {
    /// 任されたまま。やめるまで、だれも任せ直せない
    Active(Delegation),
    /// 実行した人の承諾を待っている作業のもの。先に承諾する。期限が過ぎて任せ直した、任されているものを含む
    OwnPending(Delegation),
}

/// 次の確認について、目安に達したこと。
pub struct RoundNotice {
    /// 次の工程の修正を、後の工程の確認にまとめられるとき
    pub fold: Option<Fold>,
    /// 目安を超えた項目があるとき
    pub proposal: Option<RestartNotice>,
}

/// 次の工程 `from` の修正を、`into` の確認にまとめられる。
pub struct Fold {
    pub from: BundleName,
    pub into: BundleName,
    /// from を確認した回数と、その目安
    pub rounds: i64,
    pub limit: i64,
}

/// 目安を超えた確認と、見直しを始める工程。
pub struct RestartNotice {
    pub bundle: BundleName,
    pub over: Vec<String>,
    pub origin: BundleName,
}

/// 一人で通す条件がある案件の、様子。
pub struct SoloStatus {
    /// 一人で通せない、まだ有効でない工程成果物と、その理由
    pub blocked: Vec<(BundleName, Vec<String>)>,
    /// 一人で通した工程成果物と、その要素を直した不備の訂正の変更要求
    pub passed: Vec<(BundleName, Vec<String>)>,
}

impl BundleStatus {
    pub fn is_change(&self) -> bool {
        self.bundle.stage() == Stage::Change
    }

    /// 合議の記録で有効になっているか。
    pub fn is_by_panel(&self) -> bool {
        self.confirmed.is_valid() && self.confirmed.record.as_ref().is_some_and(|record| record.by == PANEL_BY)
    }

    /// 失効した理由。
    pub fn stale_reason(&self) -> Option<&str> {
        match &self.confirmed.standing {
            Standing::Stale(stale) => Some(&stale.reason),
            Standing::Missing | Standing::Valid => None,
        }
    }
}

impl<'a> StatusReads<'a> {
    /// git に入っている音声のファイル。
    pub fn tracked_audio(&self) -> Vec<String> {
        tracked_audio(&self.loaded.root)
    }

    /// 残るリスクの表示と、容認するコマンド。対象は、任せ方を示す作業が終わっていなければ、その作業の間の記録
    pub fn remaining_risks(&self) -> Vec<String> {
        let since = self.project.open_work_since();
        self.project.risk_report(since.as_deref()).remaining_lines(true)
    }

    pub fn new(loaded: &'a LoadedSpec) -> StatusReads<'a> {
        let project = ConfirmedProject::new(loaded);
        let has_policy = policy(&loaded.spec).is_some();
        let bundles = bundle_names(&loaded.spec).into_iter().map(|bundle| {
            // ID の空の変更要求（形の誤りとして出る）は、確認できないので方法も決めない
            let is_named = bundle.stage() != Stage::Change || !bundle.change().is_empty();
            let method = (has_policy && is_named).then(|| project.method(&bundle));
            BundleStatus {
                confirmed: project.evaluate(&bundle),
                rounds: is_counted(bundle.stage()).then(|| project.rounds_used(bundle.stage())),
                solo: method.filter(|method| *method != Method::Examination),
                bundle,
            }
        });
        StatusReads { bundles: bundles.collect(), loaded, project }
    }

    /// 次に確認する工程：いちばん前の、有効でない工程。
    pub fn next(&self) -> Option<&BundleStatus> {
        self.bundles.iter().find(|status| !status.is_change() && !status.confirmed.is_valid())
    }

    /// 有効でない変更要求。前の工程が無いので、いつでも確認できる。
    pub fn open_changes(&self) -> impl Iterator<Item = &BundleStatus> {
        self.bundles.iter().filter(|status| status.is_change() && !status.confirmed.is_valid())
    }

    pub fn entrusted(&self) -> Entrusted {
        let latest = self.project.records.delegations().ok().and_then(|records| records.latest().cloned());
        match (self.project.delegation_state(), latest) {
            (DelegationState::Active, Some(delegation)) => Entrusted::ToPanel { last: delegation.last_bundle(&self.loaded.spec), delegation },
            (DelegationState::Awaiting(deadline), Some(delegation)) => Entrusted::Awaiting { delegation, deadline },
            (DelegationState::Expired(deadline), Some(delegation)) => Entrusted::Expired { delegation, deadline },
            (DelegationState::Accepted(_), Some(delegation)) => Entrusted::ToPersonAfterAccepted(delegation),
            (DelegationState::Used(_), Some(delegation)) => Entrusted::ToPersonAfter(delegation),
            _ => Entrusted::ToPerson,
        }
    }

    /// 終わっていない、承諾で終わる作業。実行した人は、git の設定のメールアドレスで決める。
    pub fn open_works(&self) -> OpenWorks {
        let records: DelegationRecords = self.project.delegations().unwrap_or_default();
        let works = records.works_for(&git::user_email(&self.loaded.root));
        let latest = records.latest().cloned();
        // 期限が過ぎて任せ直した作業は、任されていても承諾できるので、やめる案内より先に調べる
        let is_own_pending = |latest: &Delegation| works.own.first().is_some_and(|work| work.newest() == latest);
        let blocking = match latest {
            Some(latest) if is_own_pending(&latest) => Some(Blocking::OwnPending(latest)),
            Some(latest) if self.project.state_in(&records) == DelegationState::Active => Some(Blocking::Active(latest)),
            _ => None,
        };
        OpenWorks {
            blocking,
            left_behind: works.left_behind,
            own: works.own.into_iter().next().map(|work| {
                let completion = self.project.completion_of(&work);
                (work, completion)
            }),
            others: works.others,
        }
    }

    /// 工程成果物 principles の確認の状態。原則のファイルも確定の記録も無い案件では None
    pub fn principles(&self) -> Option<PrinciplesStatus> {
        let bundle = BundleName::of_stage(Stage::Principles);
        self.project.has_principles().then(|| PrinciplesStatus {
            confirmed: self.project.evaluate(&bundle),
            candidates: self.project.principle_review().added,
            bundle,
        })
    }

    /// 原則が承諾を止めている理由と、次にすること
    pub fn principle_block(&self) -> Option<PrincipleBlock> {
        self.project.principle_block()
    }

    /// 次の工程の回数が目安に達していれば、まとめ先と、まとめた確認の量。達していなければ、次の工程の確認の量。
    pub fn round_notice(&self) -> Option<RoundNotice> {
        let next = &self.next()?.bundle;
        let (rounds, limit) = (self.project.rounds_used(next.stage()), Limits::of(&self.loaded.spec).rounds);
        let into = (limit > 0 && rounds >= limit).then(|| self.fold_target(next.stage())).flatten();
        let Some(into) = into else { return Some(RoundNotice { fold: None, proposal: self.restart_notice(next, &[]) }) };
        let folded = self.project.plan_fold(into.stage()).unwrap_or_default();
        let proposal = self.restart_notice(&into, &folded);
        Some(RoundNotice { fold: Some(Fold { from: next.clone(), into, rounds, limit }), proposal })
    }

    /// まとめ先：stage より後ろの、記録の無い最初の工程。すべてに記録があれば最後の工程。
    fn fold_target(&self, stage: Stage) -> Option<BundleName> {
        let later: Vec<&BundleName> = self.bundles.iter().filter(|s| !s.is_change() && s.bundle.stage() > stage).map(|s| &s.bundle).collect();
        let unrecorded = later.iter().find(|bundle| self.project.latest_signoff(bundle).is_none());
        unrecorded.or(later.last()).map(|bundle| (*bundle).clone())
    }

    fn restart_notice(&self, bundle: &BundleName, folded: &[Stage]) -> Option<RestartNotice> {
        let checked = self.project.check_limits(bundle, folded);
        let over: Vec<String> = checked.into_iter().filter(|limit| limit.is_over).map(|limit| limit.text).collect();
        let origin = self.project.origin().map_or_else(|| bundle.clone(), BundleName::of_stage);
        (!over.is_empty()).then(|| RestartNotice { bundle: bundle.clone(), over, origin })
    }

    /// 一人で通す条件が無い案件では None。
    pub fn solo(&self) -> Option<SoloStatus> {
        policy(&self.loaded.spec)?;
        let mut solo = SoloStatus { blocked: vec![], passed: vec![] };
        for status in &self.bundles {
            let is_examined = status.confirmed.kind == SignoffKind::Examination;
            match (&status.solo, status.confirmed.is_valid()) {
                (Some(_), true) if is_examined => {
                    let files = self.project.files_of(&status.bundle);
                    let corrections = corrections_in(&self.loaded.spec, &status.bundle, &files);
                    solo.passed.push((status.bundle.clone(), corrections.into_iter().map(String::from).collect()));
                }
                (Some(Method::ApprovalNeeded(reasons)), false) => solo.blocked.push((status.bundle.clone(), reasons.clone())),
                _ => {}
            }
        }
        Some(solo)
    }

    /// まだ無いデモと、あるデモの直すべき点。
    pub fn demo_notices(&self) -> Vec<String> {
        let mut notices = self.missing_demos();
        notices.extend(demo_problems(self.loaded));
        notices
    }

    /// 検証を確認したら、製品のデモと、機能がもとにするストーリーのデモが要る。変更要求を確認したら、変更点のデモが要る。
    fn missing_demos(&self) -> Vec<String> {
        let spec = &self.loaded.spec;
        let is_missing = |script: &str| !files::join(&self.loaded.root, script).exists();
        let mut missing = vec![];
        if self.bundles.iter().any(|status| status.bundle.stage() == Stage::Verify && status.confirmed.is_valid()) {
            if is_missing(PRODUCT_SCRIPT) && is_missing(OLD_PRODUCT_SCRIPT) {
                missing.push(format!("製品のデモがまだありません（{PRODUCT_SCRIPT}）"));
            }
            let has_feature = |id: &str| spec.features.iter().any(|f| f.value.stories.iter().any(|story| story == id));
            let stories = spec.stories.iter().map(|s| s.value.id.as_str()).filter(|id| has_feature(id));
            let scripts = stories.map(|id| (id, story_script(id))).filter(|(_, script)| is_missing(script));
            missing.extend(scripts.map(|(id, script)| format!("{id} のストーリーのデモがまだありません（{script}）")));
        }
        let changes = self.bundles.iter().filter(|status| status.is_change() && status.confirmed.is_valid()).map(|status| status.bundle.change());
        let scripts = changes.map(|id| (id, change_script(id))).filter(|(_, script)| is_missing(script));
        missing.extend(scripts.map(|(id, script)| format!("{id} の変更点のデモがまだありません（{script}）")));
        missing
    }

    /// 前のバージョンが機能ごとに書いた、使わない記録のパス。
    pub fn unused_records(&self) -> Vec<String> {
        let patterns = [APPROVALS_DIR, EXAMINATIONS_DIR].map(|dir| ["feature", "verify"].map(|stage| format!("{dir}/{stage}-*.yaml")));
        let mut paths: Vec<String> = patterns.iter().flatten().flat_map(|pattern| files::glob(&self.loaded.root, pattern)).collect();
        paths.sort();
        paths
    }
}
