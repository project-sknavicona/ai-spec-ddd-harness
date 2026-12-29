//! 共通の理由：多くの要素が、同じ最初の文を理由に持つときの、その文。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use super::Material;
use super::wording::sentences;
use crate::specification::domain::identifier::WRITTEN_NUMBER_PATTERN;

static DECISION_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("ADR-{WRITTEN_NUMBER_PATTERN}(?:-[A-Z][A-Z0-9]*)*")).expect("ID の正規表現は正しい"));
/// 「決めておけるように」のように、決定を指さない「決め」は当てはまらない。
static DECIDED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"決め(た|ている|られた)|決定").expect("語の正規表現は正しい"));

/// 理由の最初の文。「。」は含めない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonReason(String);

/// 要素の理由を、共通の理由と比べた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasonClass<'a> {
    /// 理由が無い
    Missing,
    /// 共通の理由だけ
    Common,
    /// 共通の理由に、その要素だけの補足を加えたもの
    Supplemented(&'a str),
    /// 違う理由
    Different,
}

impl CommonReason {
    /// 最初の文が同じ理由が 3 件以上あり、理由のある要素の半分以上なら、共通の理由とみなす。
    /// 件数が同じ文が 2 つあれば、文字の順で後のものにする。
    pub fn find<'a>(reasons: impl IntoIterator<Item = &'a str>) -> Option<CommonReason> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for reason in reasons.into_iter().filter(|r| !r.trim().is_empty()) {
            *counts.entry(first_part(reason)).or_default() += 1;
        }
        let total: usize = counts.values().sum();
        let (first, count) = counts.into_iter().max_by_key(|(_, count)| *count)?;
        (count >= 3 && count * 2 >= total && !first.is_empty()).then(|| CommonReason(first.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn classify<'a>(&self, reason: &'a str) -> ReasonClass<'a> {
        let reason = reason.trim();
        if reason.is_empty() {
            return ReasonClass::Missing;
        }
        if first_part(reason) != self.0 {
            return ReasonClass::Different;
        }
        match reason[self.0.len()..].trim_start_matches(['。', ' ', '\n']).trim() {
            "" => ReasonClass::Common,
            supplement => ReasonClass::Supplemented(supplement),
        }
    }

    /// 文が、共通の理由とは別の決定を書いているか。「決めた」などと書くか、共通の理由に無い設計判断を挙げていれば、別の決定とみなす。
    pub fn is_other_decision(&self, text: &str) -> bool {
        DECIDED.is_match(text) || decision_ids(text).any(|id| !self.0.contains(id))
    }

    /// 補足のうち、別の決定を書いた文を連結したもの。1 文ずつでは当てはまらなければ空。
    pub fn other_decision_in(&self, supplement: &str) -> String {
        sentences(supplement).into_iter().filter(|s| self.is_other_decision(s)).collect()
    }
}

/// 理由の最初の「。」まで。「。」は含めない。
pub fn first_part(reason: &str) -> &str {
    let reason = reason.trim();
    reason.split_once('。').map_or(reason, |(first, _)| first)
}

/// 文が挙げる設計判断（ADR）の ID。書いた順。
pub fn decision_ids(text: &str) -> impl Iterator<Item = &str> {
    DECISION_ID.find_iter(text).map(|id| id.as_str())
}

/// 文が挙げる設計判断を、読む資料にする。ID の順。
pub(super) fn decisions_to_read(text: &str) -> Vec<Material> {
    decision_ids(text).collect::<BTreeSet<_>>().into_iter().map(|id| Material::Decision(id.to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplements_follow_the_common_reason() {
        let common = CommonReason::find(["旧版と同じ。", "旧版と同じ。甲", "旧版と同じ"]).unwrap();
        assert_eq!(common.as_str(), "旧版と同じ");
        assert_eq!(common.classify("旧版と同じ。\n 甲。"), ReasonClass::Supplemented("甲。"));
        assert_eq!(common.classify(" 旧版と同じ。 "), ReasonClass::Common);
        assert_eq!(common.classify("旧版と同じ（ADR-0001）"), ReasonClass::Different);
        assert_eq!(common.classify("\n"), ReasonClass::Missing);
    }

    #[test]
    fn decisions_in_a_supplement() {
        let common = CommonReason::find(["ADR-0001 に従う"; 3]).unwrap();
        assert!(common.is_other_decision("上限は 5 件に決めた") && common.is_other_decision("ADR-0002 も見る"));
        assert!(!common.is_other_decision("後で決めておける。ADR-0001 を見る"));
        assert_eq!(common.other_decision_in("甲。5 件に決めた。乙。"), "5 件に決めた。");
    }
}
