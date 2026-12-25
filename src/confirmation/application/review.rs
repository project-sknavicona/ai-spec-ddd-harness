//! AI レビューの結果を記録し、確認の前に直すことを調べる。

use super::project::ConfirmedProject;
use crate::confirmation::domain::review::{Review, ReviewInput, code_entry};
use crate::confirmation::domain::signoff::RecordedFile;
use crate::observation::application::code_digest::code_digest;
use crate::specification::domain::bundle::{BundleName, Stage};

impl ConfirmedProject<'_> {
    /// レビューする内容のハッシュ値。実装と検証では、検査範囲のコード全体のハッシュ値を加える。
    fn review_snapshot(&self, bundle: &BundleName) -> Result<Vec<RecordedFile>, String> {
        let mut files = self.snapshot(bundle)?;
        if bundle.stage() == Stage::Verify {
            files.extend(code_digest(self.loaded).as_ref().map(code_entry));
        }
        Ok(files)
    }

    /// レビュアーの結果を、今の内容のハッシュ値と一緒に記録する。記録のパスと、記録を返す。
    pub fn record_review(&self, bundle: &BundleName, input: ReviewInput, tool_version: &str, at: &str) -> Result<(String, Review), String> {
        input.check(bundle.stage())?;
        let files = self.review_snapshot(bundle)?;
        let is_signed = |spec: &[RecordedFile]| self.records.signoffs_of(bundle).iter().any(|record| record.files == spec);
        let round = self.records.review(bundle)?.map_or(1, |previous| previous.next_round(&files, &is_signed));
        let review = Review::new(bundle, round, at, tool_version, files, input);
        Ok((self.records.save_review(bundle, &review)?, review))
    }

    /// 一人で通すか、合議にかける前に、AI レビューの記録について直すこと。無ければ空。
    pub fn review_problems(&self, bundle: &BundleName) -> Vec<String> {
        match self.records.review(bundle) {
            Ok(Some(review)) => review.problems(bundle, self.review_snapshot(bundle)),
            Ok(None) => vec![format!("AI レビューの記録がありません（AI が sdh review --from <結果のファイル> {bundle} で残す）")],
            Err(reason) => vec![reason],
        }
    }
}
