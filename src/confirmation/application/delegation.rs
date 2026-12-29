//! 委任の状態と期限の始まりを、案件の記録から求める。

use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::confirmation::domain::delegation::{Delegation, DelegationRecords, DelegationState, Work};
use crate::confirmation::domain::panel::Panel;
use crate::foundation::infrastructure::clock::now;
use crate::foundation::infrastructure::git;
use crate::specification::domain::bundle::BundleName;
use crate::specification::domain::record_place::DELEGATIONS_FILE;

impl ConfirmedProject<'_> {
    /// 委任の記録。印のある委任に期限の始まりが無ければ、その委任を根拠に通った合議の記録から補う（INV-0619-DEADLINE）。
    pub fn delegations(&self) -> Result<DelegationRecords, String> {
        let mut records = self.records.delegations()?;
        for delegation in &mut records.delegations {
            let panel = |bundle: BundleName| self.records.panel(&bundle).ok().flatten();
            let panels: Vec<Panel> = delegation.last_bundles(&self.loaded.spec).into_iter().filter_map(panel).collect();
            delegation.fill_start(&panels);
        }
        Ok(records)
    }

    /// 記録 records の、いちばん新しい委任の状態。期限は今の時刻と比べる。
    pub fn state_in(&self, records: &DelegationRecords) -> DelegationState {
        records.state(&self.loaded.spec, now(), &|bundle| self.latest_signoff(bundle).map(|record| record.at))
    }

    /// 承諾で終わる作業の状態。いちばん新しい委任で決める。
    pub fn state_of(&self, work: &Work) -> DelegationState {
        work.newest().state(&self.loaded.spec, now(), &|bundle| self.latest_signoff(bundle).map(|record| record.at))
    }

    /// 委任の状態。記録を読めなければ、委任が無いとみなす。
    pub fn delegation_state(&self) -> DelegationState {
        self.state_in(&self.delegations().unwrap_or_default())
    }

    /// 今、合議の根拠にできる委任。承諾を待っているものを含む。
    pub fn usable_delegation(&self) -> Option<Delegation> {
        let records = self.delegations().ok()?;
        let is_usable = matches!(self.state_in(&records), DelegationState::Active | DelegationState::Awaiting(_));
        records.latest().filter(|_| is_usable).cloned()
    }

    /// 日時 at に bundle を確認したときの、委任の記録。書き直すことが無ければ None。
    /// 合議の記録から補った始まりも、いちばん新しい委任のものだけを書く。
    fn with_deadline_start(&self, bundle: Option<&BundleName>, at: &str) -> Result<Option<DelegationRecords>, String> {
        let (mut written, mut filled) = (self.records.delegations()?, self.delegations()?);
        if let Some(bundle) = bundle {
            filled.start_deadline(&self.loaded.spec, bundle, at);
        }
        let start = filled.latest().map(|latest| latest.confirmed_at.clone());
        let Some((latest, start)) = written.delegations.last_mut().zip(start).filter(|(latest, start)| latest.confirmed_at != *start) else {
            return Ok(None);
        };
        latest.confirmed_at = start;
        Ok(Some(written))
    }

    /// 合議を記録するときに書く、期限の始まりを足した委任の記録。合議の記録を書き換える前に求める。
    /// 委任の記録にコミットしていない変更があれば、人の書いたものと AI の書いたものが混ざるので拒否する。
    pub fn deadline_start_by_panel(&self, bundle: &BundleName, is_passed: bool, at: &str) -> Result<Option<DelegationRecords>, Refusal> {
        let started = self.with_deadline_start(is_passed.then_some(bundle), at).map_err(Refusal::unusable)?;
        if started.is_some() && git::is_dirty(&self.loaded.root, DELEGATIONS_FILE) {
            return Err(Refusal::not_allowed(format!(
                "{DELEGATIONS_FILE} に、コミットしていない変更があります。この合議で委任の期限が始まり、{DELEGATIONS_FILE} に日時を書くので、先に、任せた人にコミットしてもらってください"
            )));
        }
        Ok(started)
    }

    /// 人が最後の工程成果物を確認したときに、期限の始まりを書く。書いた記録のパスを返す。
    pub(super) fn start_deadline_by_person(&self, bundle: &BundleName, at: &str) -> Result<Option<String>, String> {
        // 委任の記録を読めないときも、人の確認は止めない
        let started = self.with_deadline_start(Some(bundle), at).ok().flatten();
        started.map(|records| self.records.save_delegations(&records)).transpose()
    }
}
