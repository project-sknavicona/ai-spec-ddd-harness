//! 警告に受容を当てはめる。

use std::collections::BTreeMap;

use super::confirmed::{WaiverEntries, WaiverEntry};
use super::finding::{AppliedWaiver, WaiverKey};
use super::law::LawOutcome;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::record_place::ACCEPTANCES_FILE;

/// 受容した警告に印を付ける。期限の日までは受容済みで、次の日から警告に戻る（INV-0504-WAIVER-UNTIL）。
/// 記録を読めないときと、今日の日付が無くて期限を確認できないときは、そのことを未観測として出す。
pub fn apply_waivers(waivers: &WaiverEntries, today: Option<&str>, outcome: &mut LawOutcome) {
    let entries = match waivers {
        Ok(entries) => entries,
        Err(reason) => {
            outcome.unobserved.push(Unobserved::new(ACCEPTANCES_FILE, reason.as_str()));
            return;
        }
    };
    let deadlines = latest_deadlines(entries);
    let mut unchecked = 0;
    for finding in &mut outcome.findings {
        let Some(until) = WaiverKey::of(finding).and_then(|key| deadlines.get(&key).copied()) else { continue };
        let expired = !until.is_empty() && today.is_some_and(|today| today > until);
        if today.is_none() && !until.is_empty() {
            unchecked += 1;
        }
        finding.waiver = Some(AppliedWaiver { until: until.to_string(), expired });
    }
    if unchecked > 0 {
        let reason = "今日の日付（--today）が渡されていないので、期限を過ぎたかを確認していない";
        outcome.unobserved.push(Unobserved::new(format!("受容の見直しの期限（{unchecked} 件）"), reason));
    }
}

/// 鍵ごとの見直しの期限。同じ警告の受容が重なれば、遅いほうにする。期限の無いもの（空）を、最も遅いとみなす。
fn latest_deadlines(entries: &[WaiverEntry]) -> BTreeMap<&WaiverKey, &str> {
    let mut deadlines: BTreeMap<&WaiverKey, &str> = BTreeMap::new();
    for entry in entries {
        let until = deadlines.entry(&entry.key).or_insert(&entry.until);
        if !until.is_empty() && (entry.until.is_empty() || entry.until.as_str() > *until) {
            *until = &entry.until;
        }
    }
    deadlines
}
