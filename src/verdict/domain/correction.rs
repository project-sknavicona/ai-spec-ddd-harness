//! 初期の要求定義の不備を直した変更要求（原因の種類が correction）の集計。
//! 同じ工程や同じ要素に集中しているかを、人が見るために使う。集中しているかどうかは判断しない。

use std::collections::{BTreeMap, BTreeSet};

use super::step::Step;
use crate::specification::domain::spec::Spec;
use crate::specification::domain::vocabulary::CAUSE_CORRECTION;

/// 不備の訂正の集計。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Corrections {
    /// 不備の訂正の変更要求の ID。ファイルの順
    pub changes: Vec<String>,
    /// 工程ごとの件数。工程の順で、0 件の工程は入れない。1 つの変更要求は、工程ごとに 1 回だけ数える
    pub by_step: Vec<(Step, usize)>,
    /// 要素ごとの件数。多い順で、同じ件数なら名前の順
    pub by_element: Vec<(String, usize)>,
    /// 原因の種類を書いていない変更要求の数。上の件数には入れていない
    pub without_cause: usize,
}

impl Corrections {
    pub fn count(spec: &Spec) -> Corrections {
        let (mut steps, mut elements) = (BTreeMap::<Step, usize>::new(), BTreeMap::<&str, usize>::new());
        let changes = || spec.changes.iter().map(|c| &c.value);
        let corrections = || changes().filter(|c| c.cause == CAUSE_CORRECTION);
        for change in corrections() {
            let affected: BTreeSet<&str> = change.affects.iter().map(String::as_str).collect();
            let affected_steps: BTreeSet<Step> = affected.iter().filter_map(|element| Step::of_element(spec, element)).collect();
            affected_steps.into_iter().for_each(|step| *steps.entry(step).or_default() += 1);
            affected.into_iter().for_each(|element| *elements.entry(element).or_default() += 1);
        }
        let mut by_element: Vec<(String, usize)> = elements.into_iter().map(|(element, n)| (element.to_string(), n)).collect();
        by_element.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        Corrections {
            changes: corrections().map(|c| c.id.clone()).collect(),
            by_step: steps.into_iter().collect(),
            by_element,
            without_cause: changes().filter(|c| c.cause.is_empty()).count(),
        }
    }
}
