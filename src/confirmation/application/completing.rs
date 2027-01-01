//! AI に任せた作業を、人が承諾する手続き（INV-0620-ACCEPTED-CONTENT）。承諾できるかは、工程の状態と資料でも使う。

use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::confirmation::domain::delegation::{CompletedBundle, Work, is_not_after};
use crate::specification::domain::bundle::{BundleName, Stage};

/// 承諾してよいと分かった作業の内容。
#[derive(Debug, Clone, PartialEq)]
pub struct Completion {
    /// 承諾する確認
    pub completed: Vec<CompletedBundle>,
    /// AI レビューの記録が無く、確認からコードが変わったかを調べていないか
    pub is_code_unchecked: bool,
}

/// 承諾できない理由。
#[derive(Debug, Clone, PartialEq)]
pub enum NotCompletable {
    /// 最後の工程成果物の確認が有効でない
    Unconfirmed(Refusal),
    /// この作業で確認した変更要求が無い
    NoChange(Refusal),
    /// 受領証か AI レビューの記録が、今の内容のものでないか、問題が残っている
    Unchecked(Refusal),
    /// 原則が承諾を止めている。次にすることは、原則の状態で決まる
    Principles(Refusal, &'static str),
}

impl NotCompletable {
    pub fn refusal(&self) -> &Refusal {
        match self {
            NotCompletable::Unconfirmed(refusal) | NotCompletable::NoChange(refusal) | NotCompletable::Unchecked(refusal) | NotCompletable::Principles(refusal, _) => refusal,
        }
    }

    /// 次にすること。
    pub fn next_step(&self) -> &'static str {
        match self {
            NotCompletable::Unconfirmed(_) => "有効でない確認を済ませる。どの工程からかは、sdh status に出ます",
            NotCompletable::NoChange(_) => "この作業の変更要求を確認する",
            NotCompletable::Principles(_, next_step) => next_step,
            NotCompletable::Unchecked(_) => "AI が問題を直し、sdh attest と sdh review をやり直す。済むまで承諾できません",
        }
    }
}

impl ConfirmedProject<'_> {
    /// 作業を承諾できるか。人の端末か、だれの作業かは調べない。
    pub fn completion_of(&self, work: &Work) -> Result<Completion, NotCompletable> {
        let targets = self.bundles_to_accept(work);
        if targets.is_empty() {
            let text = format!("承諾する変更要求がありません。ストーリー {} の変更要求を、任せてから確認したものが 1 つもありません", work.story());
            return Err(NotCompletable::NoChange(Refusal::not_ready(text)));
        }
        let (mut completed, mut invalid) = (vec![], vec![]);
        for bundle in &targets {
            let current = self.evaluate(bundle);
            match current.record.as_ref().filter(|_| current.is_valid()) {
                Some(record) => completed.push(CompletedBundle { bundle: bundle.to_string(), at: record.at.clone() }),
                None => invalid.push(bundle.to_string()),
            }
        }
        // 原則のファイルが読めないときと、原則を直したことで確認が失効しているときは、そのことを先に出す
        let block = self.principle_block();
        let is_stale_by_principles = !self.stages_stale_by_principles().is_empty();
        if let Some(block) = block.as_ref().filter(|block| block.is_broken_file || is_stale_by_principles) {
            return Err(NotCompletable::Principles(Refusal::not_ready(block.reason.clone()), block.next_step));
        }
        if !invalid.is_empty() {
            let text = format!("{} の確認が有効ではありません", invalid.join("・"));
            return Err(NotCompletable::Unconfirmed(Refusal::not_ready(text)));
        }
        // 原則の候補などは、受領証と AI レビューの記録を調べる前に出す。先に直すと、この 2 つは再作成が必要になる
        if let Some(block) = block {
            return Err(NotCompletable::Principles(Refusal::not_ready(block.reason), block.next_step));
        }
        let verify = BundleName::of_stage(Stage::Verify);
        if !work.newest().is_change() {
            self.check_verify_receipt(&verify).map_err(NotCompletable::Unchecked)?;
        }
        let has_review = !matches!(self.records.review(&verify), Ok(None));
        let problems = if has_review { self.review_problems(&verify) } else { vec![] };
        if !problems.is_empty() {
            let text = "実装と検証の AI レビューの記録に、承諾の前に直すことがあります";
            return Err(NotCompletable::Unchecked(Refusal::not_ready(text).with_items(&problems)));
        }
        Ok(Completion { completed, is_code_unchecked: work.newest().is_change() && !has_review })
    }

    /// 承諾の対象にする工程成果物。変更要求の作業では、この作業を任せる前に確認し終えた変更要求を除く。
    fn bundles_to_accept(&self, work: &Work) -> Vec<BundleName> {
        let mut bundles = work.newest().last_bundles(&self.loaded.spec);
        if work.newest().is_change() {
            let is_before = |at: &str| is_not_after(at, &work.oldest().at) && !is_not_after(&work.oldest().at, at);
            bundles.retain(|bundle| !self.latest_signoff(bundle).is_some_and(|record| is_before(&record.at)));
        }
        bundles
    }
}
