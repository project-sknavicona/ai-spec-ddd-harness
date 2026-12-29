//! どの変更要求の出典（sources）にもなっていない観測記録。直すか仕様を変えるかが、まだ決まっていない。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::specification::domain::change::Observation;
use crate::specification::domain::identifier::{is_time_number, keyword};
use crate::specification::domain::spec::Spec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnclaimedObservation {
    /// ID。書いていない観測記録では、ファイルのパス
    pub name: String,
    pub title: String,
    /// 関わる通しの約束・不変条件・法則。`通しの約束 E2E-0001` の形で、relates_to の順
    pub promises: Vec<String>,
    /// 並べる順。キーワードの無い ID を先にし、4 桁以上の数字の番号・作った日時の番号の順にする
    order: Order,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    /// 数字の番号で終わる ID。番号の順
    Number(u64),
    /// 作った日時を表す 8 文字の番号で終わる ID。文字の順が、作った順になる
    Time,
    /// キーワードで終わる ID。文字の順
    Keyword,
}

impl Order {
    fn of(id: &str) -> Order {
        if !keyword(id).is_empty() {
            return Order::Keyword;
        }
        let number = id.rsplit('-').next().unwrap_or(id);
        if is_time_number(number) { Order::Time } else { number.parse().map_or(Order::Keyword, Order::Number) }
    }
}

impl UnclaimedObservation {
    /// 約束に関わるものを先に並べた一覧。その中は、キーワードの無い ID（数の番号、8 文字の番号の順）、キーワードのある ID（文字の順）。
    pub fn list(spec: &Spec) -> Vec<UnclaimedObservation> {
        let promises = promise_kinds(spec);
        let claimed: BTreeSet<&str> = spec.changes.iter().flat_map(|c| &c.value.sources).map(String::as_str).collect();
        // ID の無い観測記録は、変更要求の出典に書けない
        let is_claimed = |o: &Observation| !o.id.is_empty() && claimed.contains(o.id.as_str());
        let unclaimed = spec.observations.iter().filter(|o| !is_claimed(&o.value));
        let mut listed: Vec<UnclaimedObservation> = unclaimed.map(|o| UnclaimedObservation::new(&o.value, &o.path, &promises)).collect();
        listed.sort_by_cached_key(|o| (o.promises.is_empty(), o.order, o.name.clone(), o.to_string()));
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
            order: Order::of(id),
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
