//! 委任の状態を、案件の記録から求める。

use super::project::ConfirmedProject;
use crate::confirmation::domain::delegation::{Delegation, DelegationState};

impl ConfirmedProject<'_> {
    /// 委任の状態。記録を読めなければ、委任が無いとみなす。
    pub fn delegation_state(&self) -> DelegationState {
        let records = self.records.delegations().unwrap_or_default();
        records.state(&self.loaded.spec, &|bundle| self.latest_signoff(bundle).map(|record| record.at))
    }

    /// 今、任されている委任。
    pub fn active_delegation(&self) -> Option<Delegation> {
        let is_active = self.delegation_state() == DelegationState::Active;
        is_active.then(|| self.records.delegations().ok()?.latest().cloned()).flatten()
    }
}
