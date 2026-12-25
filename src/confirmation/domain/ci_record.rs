//! CI で検査する審査・承認の記録（方針 CiRecords、POL-0603-CI-RECORDS）の規則のうち、値だけで決まるもの。
//! 記録と git の履歴を読む処理は [`crate::confirmation::application::ci_records`] にある。

use super::same_person::SamePerson;
use super::signoff::kind_of_stage;
use super::solo::{Method, is_trusted, policy};
use crate::specification::domain::bundle::BundleName;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::confirmed::SignoffKind;

/// CI で見つかった、記録の誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiProblem {
    /// 案件のルートからのパス。1 つの記録に限らない誤りなら空
    pub file: String,
    pub message: String,
}

/// 今の記録が、取り消し（sdh undo）で復元した前の版か。versions は、コミットごとの記録のハッシュ値で、新しい順。
/// 違う版より前に、今と同じ版があれば、復元したものとみなす。
pub fn is_restored(versions: &[Option<String>]) -> bool {
    let Some((Some(current), earlier)) = versions.split_first() else { return false };
    let is_current = |version: &Option<String>| version.as_ref() == Some(current);
    earlier.iter().skip_while(|version| is_current(version)).any(is_current)
}

/// 承認の工程を、一人で通した記録か。
pub fn is_solo(kind: SignoffKind, bundle: &BundleName) -> bool {
    kind == SignoffKind::Examination && kind_of_stage(bundle.stage()) == SignoffKind::Approval
}

/// 一人で通した記録の、条件と信頼する作者の誤り。method は、今の内容で決めた確認の方法。
pub fn solo_problems(spec: &Spec, bundle: &BundleName, method: &Method, by: &str) -> Vec<String> {
    let needed = match method {
        Method::Examination | Method::Solo => None,
        Method::Approval => Some("一人で通す条件（review.solo）が書かれていない".to_string()),
        Method::ApprovalNeeded(reasons) => Some(reasons.join("／")),
    };
    let mut problems: Vec<String> = needed.iter().map(|why| format!("{bundle} は、一人では通せません（書いた人以外の承認が要る）：{why}")).collect();
    if !policy(spec).is_some_and(|solo| is_trusted(solo, by)) {
        problems.push(format!("{bundle} を一人で通した人（{by}）が、信頼する作者の一覧（review.solo.trusted）に入っていません"));
    }
    problems
}

/// 同じ範囲で harness.yaml を変えた人 authors の中に、一人で通した人がいる誤り。
pub fn condition_change_problem(bundle: &BundleName, by: &str, authors: &str) -> Option<String> {
    let changed = authors.lines().map(str::trim).any(|author| !author.is_empty() && SamePerson::is(author, by));
    changed.then(|| {
        format!(
            "{bundle} を一人で通した人（{by}）が、同じ範囲で spec/harness.yaml（一人で通す条件のあるファイル）を変えています。条件の変更は、別の人が確認してから使います"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_needs_a_different_version_between() {
        let versions = |ids: &str| ids.chars().map(|c| (c != '-').then(|| c.to_string())).collect::<Vec<_>>();
        for (ids, want) in [("aba", true), ("a-a", true), ("aaba", true), ("a", false), ("aa", false), ("ab", false), ("-a-", false), ("abb", false), ("", false)] {
            assert_eq!(is_restored(&versions(ids)), want, "{ids}");
        }
    }
}
