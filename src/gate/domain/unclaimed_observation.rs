//! どの変更要求の出典（sources）にもなっていない観測記録。直すか仕様を変えるかが、まだ決まっていない。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::specification::domain::change::Observation;
use crate::specification::domain::spec::Spec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnclaimedObservation {
    /// ID。書いていない観測記録では、ファイルのパス
    pub name: String,
    pub title: String,
    /// 関わる通しの約束・不変条件・法則。`通しの約束 E2E-0001` の形で、relates_to の順
    pub promises: Vec<String>,
    /// ID の最後の番号。番号で終わらなければ、最後に並ぶ大きい数
    number: u64,
}

impl UnclaimedObservation {
    /// 約束に関わるものを先に、その中は ID の番号の順に並べた一覧。
    pub fn list(spec: &Spec) -> Vec<UnclaimedObservation> {
        let promises = promise_kinds(spec);
        let claimed: BTreeSet<&str> = spec.changes.iter().flat_map(|c| &c.value.sources).map(String::as_str).collect();
        // ID の無い観測記録は、変更要求の出典に書けない
        let is_claimed = |o: &Observation| !o.id.is_empty() && claimed.contains(o.id.as_str());
        let unclaimed = spec.observations.iter().filter(|o| !is_claimed(&o.value));
        let mut listed: Vec<UnclaimedObservation> = unclaimed.map(|o| UnclaimedObservation::new(&o.value, &o.path, &promises)).collect();
        listed.sort_by_cached_key(|o| (o.promises.is_empty(), o.number, o.name.clone(), o.to_string()));
        listed
    }

    fn new(observation: &Observation, path: &str, promise_kinds: &BTreeMap<&str, &str>) -> UnclaimedObservation {
        let mut promises: Vec<String> = vec![];
        for id in &observation.relates_to {
            let promise = promise_kinds.get(id.as_str()).map(|kind| format!("{kind} {id}"));
            promises.extend(promise.filter(|promise| !promises.contains(promise)));
        }
        let id = &observation.id;
        UnclaimedObservation {
            name: if id.is_empty() { path } else { id }.to_string(),
            title: observation.title.clone(),
            promises,
            number: id.rsplit('-').next().and_then(|number| number.parse().ok()).unwrap_or(u64::MAX),
        }
    }
}

impl fmt::Display for UnclaimedObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.name, self.title)?;
        if self.promises.is_empty() { Ok(()) } else { write!(f, "（{} に関わる）", self.promises.join("・")) }
    }
}

/// 通しの約束・不変条件・法則の、ID と種類の呼び名。
fn promise_kinds(spec: &Spec) -> BTreeMap<&str, &'static str> {
    let end_to_end = spec.flows.iter().flat_map(|f| &f.value.end_to_end).map(|e| (e.id.as_str(), "通しの約束"));
    let aggregates = spec.models.iter().flat_map(|m| &m.value.aggregates);
    let invariants = aggregates.flat_map(|a| &a.invariants).map(|i| (i.id.as_str(), "不変条件"));
    let laws = spec.laws.iter().flat_map(|l| &l.value.laws).map(|l| (l.id.as_str(), "法則"));
    end_to_end.chain(invariants).chain(laws).collect()
}
