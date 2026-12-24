//! 警告を受け容れる手続き：受け容れられる警告を選び、受容を記録する。

use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::confirmation::domain::waiver::Waiver;
use crate::specification::domain::bundle::{BundleName, bundle_names};
use crate::verdict::domain::finding::{Finding, Severity};
use crate::verdict::domain::report::Report;

/// 法則と先頭の位置が合う警告のうち、受け容れられるもの。until は、付ける見直しの期限（無ければ空）。
/// 受容済みの警告は、期限のある受容か、期限を付けるときだけ、受け容れ直せる。
pub fn waivable<'a>(report: &'a Report, law: &str, at: &str, until: &str) -> Result<Vec<&'a Finding>, Refusal> {
    let is_named = |f: &&Finding| f.law == law && f.trace.first().map_or("", String::as_str) == at;
    let named: Vec<&Finding> = report.findings.iter().filter(is_named).collect();
    if let Some(error) = named.iter().find(|f| f.severity == Severity::Error) {
        return Err(Refusal::not_allowed(format!("エラーは受け容れられません：{}", error.message)));
    }
    let has_deadline = |f: &Finding| f.waiver.as_ref().is_some_and(|w| !w.until.is_empty());
    let waivable: Vec<&Finding> = named.into_iter().filter(|f| !f.is_accepted() || has_deadline(f) || !until.is_empty()).collect();
    if waivable.is_empty() {
        return Err(Refusal::not_allowed(
            "受け容れていない警告で、その法則と位置のものはありません（期限の無い受容に期限を付けるときは --until）",
        ));
    }
    Ok(waivable)
}

impl ConfirmedProject<'_> {
    /// 位置のファイルが入る、最初の工程の工程成果物。受容したら、この工程成果物を確認し直す。
    pub fn bundle_at(&self, at: &str) -> Result<BundleName, Refusal> {
        let file = at.rsplit_once(':').map_or(at, |(file, _)| file);
        let has_file = |bundle: &BundleName| self.files_of(bundle).iter().any(|f| f == file);
        let found = bundle_names(&self.loaded.spec).into_iter().find(has_file);
        found.ok_or_else(|| Refusal::not_allowed(format!("{file} が、どの工程の工程成果物にも入っていません")))
    }

    /// 受容を記録する。同じ警告の前の受容は、置き換える。
    pub fn save_waivers(&self, waivers: Vec<Waiver>) -> Result<String, String> {
        let mut records = self.records.waivers()?;
        records.replace(waivers);
        self.records.save_waivers(&records)
    }
}
