//! 見直しの提案：確認の回数と変更の量が目安を超えたら、工程を最初から確認し直すことを人に提案する。
//! 提案するだけで、見直すかどうかは人が決める。

use super::change_amount::{ChangeAmount, Share};
use crate::specification::domain::bundle::BundleName;
use crate::specification::domain::harness::Rework;
use crate::specification::domain::spec::Spec;

/// 見直しを提案する目安（harness.yaml の `review.rework`）。0 の目安は使わない。割合は百分率。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// 1 つの工程を確認する回数。超えると提案する
    pub rounds: i64,
    /// 1 回の確認に入る工程の数。この数以上で提案する
    pub max_stages: i64,
    /// 変わった行の割合
    pub diff_percent: i64,
    /// 主要な要素の、追加・削除の割合
    pub root_percent: i64,
    /// 変わったファイルに触れる機能仕様の割合
    pub feature_percent: i64,
}

impl Limits {
    /// 案件に書いてある目安。書いていない項目は、既定の値にする。
    pub fn of(spec: &Spec) -> Limits {
        let written = spec.harness.as_ref().and_then(|h| h.value.review.as_ref()).and_then(|r| r.rework.clone());
        let Rework { rounds, max_stages, diff_percent, root_percent, feature_percent } = written.unwrap_or_default();
        Limits {
            rounds: rounds.unwrap_or(2),
            max_stages: max_stages.unwrap_or(3),
            diff_percent: diff_percent.unwrap_or(20),
            root_percent: root_percent.unwrap_or(10),
            feature_percent: feature_percent.unwrap_or(50),
        }
    }
}

/// 目安 1 つを調べた結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedLimit {
    pub is_over: bool,
    pub text: String,
}

impl CheckedLimit {
    /// 画面に出す 1 行。
    pub fn line(&self) -> String {
        format!("[{}] {}", if self.is_over { "目安を超えた" } else { "目安の内" }, self.text)
    }
}

/// 確認しようとしている工程の、回数と変更の量。
pub struct Confirming<'a> {
    pub bundle: &'a BundleName,
    /// 今回で、見直しの後の何回目になるか
    pub round: i64,
    /// 1 回の確認に入る工程成果物。自分を含み、工程の順
    pub stages: &'a [BundleName],
    /// 前回の確認からの変更の量。前回の記録が無ければ None
    pub amount: Option<ChangeAmount>,
}

impl Confirming<'_> {
    /// 目安ごとに調べる。使わない目安と、もとになる数が 0 の割合は出さない。
    pub fn check(&self, limits: &Limits) -> Vec<CheckedLimit> {
        let mut checked = vec![];
        if limits.rounds > 0 {
            let text = format!("{} を確認するのは、見直しの後 {} 回目（目安 {} 回まで）", self.bundle, self.round, limits.rounds);
            checked.push(CheckedLimit { is_over: self.round > limits.rounds, text });
        }
        if limits.max_stages > 0 {
            let names = self.stages.iter().map(BundleName::to_string).collect::<Vec<_>>().join("・");
            let text = format!("1 回の確認に入る工程：{} 工程（{names}。目安 {} 工程以上で提案）", self.stages.len(), limits.max_stages);
            checked.push(CheckedLimit { is_over: self.stages.len() as i64 >= limits.max_stages, text });
        }
        let Some(amount) = &self.amount else { return checked };
        let mut check_share = |share: Share, limit: i64, text: &dyn Fn(usize) -> String| {
            if limit > 0 && share.total > 0 {
                checked.push(CheckedLimit { is_over: share.reaches(limit), text: text(share.percent()) });
            }
        };
        let Share { count, total } = amount.lines;
        let limit = limits.diff_percent;
        check_share(amount.lines, limit, &|percent| format!("前回の確認からの差分：{percent}%（{count} 行 / {total} 行。目安 {limit}%）"));
        let Share { count, total } = amount.elements;
        let limit = limits.root_percent;
        let names = if amount.changed_elements.is_empty() { String::new() } else { format!("：{}", amount.changed_elements.join("・")) };
        check_share(amount.elements, limit, &|percent| {
            format!("主要な要素（コンテキスト・集約・流れ）の追加・削除：{percent}%（{count} / {total}。目安 {limit}%）{names}")
        });
        let Share { count, total } = amount.features;
        let limit = limits.feature_percent;
        check_share(amount.features, limit, &|percent| format!("変わったファイルに触れる機能仕様：{percent}%（{count} / {total}。目安 {limit}%）"));
        checked
    }
}
