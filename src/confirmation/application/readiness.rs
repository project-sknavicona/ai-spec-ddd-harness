//! 確認の前提：受領証（INV-0604-RECEIPT）と、残っているエラー（INV-0606-NO-ERROR）を調べる。審査・承認・合議で共通に使う。

use super::judging::Judging;
use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::attestation::application::receipts::{acceptance_ids, find_receipt};
use crate::attestation::domain::outcome::AcceptanceResult;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::finding::{Finding, Severity};
use crate::verdict::domain::report::Report;

type AcceptanceId = crate::attestation::domain::acceptance_id::AcceptanceId;

impl ConfirmedProject<'_> {
    /// 受領証で、受入基準がすべて pass かを調べる。failed は、通っていないものの前に出す文。
    fn check_receipt(&self, acceptance: &[AcceptanceId], failed: &str) -> Result<(), Refusal> {
        let found = find_receipt(&self.loaded.root).map_err(|reason| Refusal::not_ready(reason.to_string()))?;
        if found.receipt.dirty {
            return Err(Refusal::not_ready(
                "受領証は、コミットしていない変更がある状態で作られています。コミットしてから sdh attest をやり直してください",
            ));
        }
        let shown = |id: &AcceptanceId| match found.receipt.results.get(id) {
            Some(AcceptanceResult::Pass) => None,
            Some(result) if !result.name().is_empty() => Some(format!("{id}：{}", result.name())),
            _ => Some(format!("{id}：結果なし")),
        };
        let bad: Vec<String> = acceptance.iter().filter_map(shown).collect();
        if bad.is_empty() { Ok(()) } else { Err(Refusal::not_ready(format!("{failed}：{}", bad.join("、")))) }
    }

    /// 実装と検証なら、全機能仕様の受入基準が受領証で通っているかを調べる。ほかの工程では調べない。
    pub fn check_verify_receipt(&self, bundle: &BundleName) -> Result<(), Refusal> {
        if bundle.stage() != Stage::Verify {
            return Ok(());
        }
        self.check_receipt(&acceptance_ids(&self.loaded.spec), "受領証で、通っていない受入基準があります")
    }

    /// 変更要求なら、影響範囲の受入基準が受領証で通っているかを調べる。受領証を調べなかったときは、その理由を返す。
    pub fn check_change_receipt(&self, bundle: &BundleName, judging: &dyn Judging, report: &Report) -> Result<Option<&'static str>, Refusal> {
        if bundle.stage() != Stage::Change {
            return Ok(None);
        }
        let id = bundle.change();
        // 影響ありの仕様が 1 つも無いのは、affects のどの要素からも、つながりをたどれなかったとき
        let impact = judging.impact(self.loaded, report, id).ok().filter(|impact| !impact.spec.is_empty());
        match impact.map(|impact| impact.acceptance) {
            None => Ok(Some("affects の要素から影響範囲をたどれないので、テストの受領証は検査していません")),
            Some(affected) if affected.is_empty() => {
                Ok(Some("影響範囲に受入基準が無いので、テストの受領証は検査していません（影響範囲は sdh impact で見られます）"))
            }
            Some(affected) => {
                let failed = format!("変更要求 {id} の影響範囲（sdh impact {id}）に入る受入基準のうち、受領証で通っていないものがあります");
                self.check_receipt(&affected, &failed).map(|()| None)
            }
        }
    }
}

/// 工程成果物に関わる指摘を、エラーと警告に分けたもの。
pub struct RelatedFindings<'a> {
    pub errors: Vec<&'a Finding>,
    pub warnings: Vec<&'a Finding>,
}

impl<'a> RelatedFindings<'a> {
    /// 位置が files のどれかにある指摘を選ぶ。実装と検証では、すべての指摘を選ぶ。
    /// 保留した指摘は、その名前を書く工程か、その後の工程の確認なら、同じようにエラーとして選ぶ（INV-0606-NO-ERROR）。
    /// 工程の前後は [`Stage`] の順で比べる。変更要求は、どの書く工程よりも後になる。
    pub fn of(report: &'a Report, bundle: &BundleName, files: &[String]) -> RelatedFindings<'a> {
        let has = |path: &str| files.iter().any(|f| f == path);
        let is_inside = |at: &String| has(at) || at.rsplit_once(':').is_some_and(|(path, _)| has(path));
        let due = report.deferred.iter().filter(|d| d.written_in() <= bundle.stage()).map(|d| &d.finding);
        let related = report.findings.iter().chain(due).filter(|f| bundle.stage() == Stage::Verify || f.trace.iter().any(is_inside));
        let (errors, warnings) = related.partition(|f| f.severity == Severity::Error);
        RelatedFindings { errors, warnings }
    }

    /// エラーが残っていれば、確認を受け付けない。next は、直した後にすること。
    pub fn refuse_errors(&self, bundle: &BundleName, next: &str) -> Result<(), Refusal> {
        if self.errors.is_empty() {
            return Ok(());
        }
        let lines: String = self.errors.iter().map(|f| format!("\n  [エラー] {}", finding_text(f))).collect();
        Err(Refusal::not_ready(format!("{bundle} に関わるエラーが {} 件あります。直してから{next}{lines}", self.errors.len())))
    }
}

/// 指摘の、法則・先頭の位置・メッセージ。
pub fn finding_text(finding: &Finding) -> String {
    format!("{} {} {}", finding.law, finding.trace.first().map_or("", String::as_str), finding.message)
}
