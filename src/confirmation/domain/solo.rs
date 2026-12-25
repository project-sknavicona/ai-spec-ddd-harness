//! 一人で通す条件（harness.yaml の `review.solo`）。工程成果物の中身だけで決め、誰が書いたかでは決めない。

use std::collections::BTreeSet;

use super::same_person::SamePerson;
use super::signoff::kind_of_stage;
use crate::foundation::domain::path::match_path;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::harness::Solo;
use crate::specification::domain::spec::Spec;
use crate::specification::domain::vocabulary::CAUSE_CORRECTION;
use crate::verdict::domain::confirmed::SignoffKind;

/// またがるコンテキストの数の上限の、既定の値。
const DEFAULT_MAX_CONTEXTS: i64 = 1;
/// AI レビューの回数の上限の、既定の値。
const DEFAULT_MAX_ROUNDS: i64 = 4;

/// 工程成果物を確認する方法。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    /// 審査の工程
    Examination,
    /// 承認の工程で、一人で通す条件の記載が無い
    Approval,
    /// 承認の工程だが、条件をすべて満たすので、書いた本人の審査で足りる
    Solo,
    /// 条件の記載はあるが、満たさないので承認が要る。その理由
    ApprovalNeeded(Vec<String>),
}

impl Method {
    pub fn kind(&self) -> SignoffKind {
        match self {
            Method::Examination | Method::Solo => SignoffKind::Examination,
            Method::Approval | Method::ApprovalNeeded(_) => SignoffKind::Approval,
        }
    }

    /// 方法を決める。files は工程成果物のファイル、review_round は AI レビューの記録の回数。
    pub fn decide(spec: &Spec, bundle: &BundleName, files: &[String], review_round: Option<i64>) -> Method {
        if kind_of_stage(bundle.stage()) == SignoffKind::Examination {
            return Method::Examination;
        }
        let Some(solo) = policy(spec) else { return Method::Approval };
        let reasons = reasons_for_approval(spec, solo, bundle, files, review_round);
        if reasons.is_empty() { Method::Solo } else { Method::ApprovalNeeded(reasons) }
    }
}

/// 案件に書いてある、一人で通す条件。
pub fn policy(spec: &Spec) -> Option<&Solo> {
    spec.harness.as_ref()?.value.review.as_ref()?.solo.as_ref()
}

/// 信頼する作者の一覧に入っているか。前後の空白は無視する。
pub fn is_trusted(solo: &Solo, who: &str) -> bool {
    solo.trusted.iter().any(|t| SamePerson::is(t.trim(), who.trim()))
}

/// 承認が要る理由。条件をすべて満たせば空。
fn reasons_for_approval(spec: &Spec, solo: &Solo, bundle: &BundleName, files: &[String], review_round: Option<i64>) -> Vec<String> {
    let mut reasons = vec![];
    let stage = bundle.stage().name();
    if !solo.stages.iter().any(|s| s == stage) {
        reasons.push(format!("工程 {stage} が、一人で通してよい工程（review.solo.stages）に入っていない"));
    }
    let protected: Vec<&str> = files.iter().filter(|f| solo.always_approve.iter().any(|p| match_path(p, f))).map(String::as_str).collect();
    if !protected.is_empty() {
        reasons.push(format!("必ず承認が要るファイル（review.solo.always_approve）を含む：{}", protected.join("・")));
    }
    let max_contexts = solo.max_contexts.unwrap_or(DEFAULT_MAX_CONTEXTS);
    let contexts = contexts_in(files);
    if contexts.len() as i64 > max_contexts {
        let names = contexts.iter().copied().collect::<Vec<_>>().join("・");
        reasons.push(format!("{} 個のコンテキストにまたがる（上限 {max_contexts}）：{names}", contexts.len()));
    }
    if let Some(max) = solo.max_corrections {
        let corrections = corrections_in(spec, bundle, files);
        if corrections.len() as i64 > max {
            let ids = corrections.iter().copied().collect::<Vec<_>>().join("・");
            reasons.push(format!("不備の訂正（cause: correction）の変更要求が {} 件ある（上限 {max}）：{ids}", corrections.len()));
        }
    }
    let change = spec.changes.iter().rfind(|c| c.value.id == bundle.change());
    if bundle.stage() == Stage::Change && change.is_some_and(|c| c.value.rollback.trim().is_empty()) {
        reasons.push("変更要求に、ロールバックの手順（rollback）が書かれていない".into());
    }
    let max_rounds = solo.max_rounds.unwrap_or(DEFAULT_MAX_ROUNDS);
    if let Some(round) = review_round.filter(|round| *round > max_rounds) {
        reasons.push(format!("AI レビューが {round} 回目で、まだ収束していない（上限 {max_rounds} 回）"));
    }
    reasons
}

/// ファイルに含まれるモデルの、コンテキストの名前。
fn contexts_in(files: &[String]) -> BTreeSet<&str> {
    files.iter().filter_map(|f| f.strip_prefix("spec/contexts/")?.strip_suffix("/model.yaml")).collect()
}

/// ファイルにある要素を直した、不備の訂正の変更要求の ID。自分自身は数えない。
pub fn corrections_in<'a>(spec: &'a Spec, bundle: &BundleName, files: &[String]) -> BTreeSet<&'a str> {
    let changes = spec.changes.iter().map(|c| &c.value).filter(|c| c.cause == CAUSE_CORRECTION && c.id != bundle.change());
    let touches = |element: &String| spec.file_of(element).is_some_and(|file| files.iter().any(|f| f == file));
    changes.filter(|c| c.affects.iter().any(touches)).map(|c| c.id.as_str()).collect()
}
