//! 基点の結果と今の結果の比較：解消・新規・継続と、干渉の候補（POL-0505-INTERFERENCE）。

use std::collections::BTreeSet;

use super::deferred::DeferredFinding;
use super::finding::{ComparisonKey, Finding};

/// 観測が付けた ID。解消した違反と新しい違反が、同じ観測事実を根拠にしたかを調べる。
type FactId = crate::observation::domain::fact::FactId;

/// 基点の結果との比較。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// 基点に指定したコミットの名前
    pub base: String,
    /// 基点にだけある指摘
    pub resolved: Vec<Finding>,
    /// 今だけにある指摘
    pub new: Vec<Finding>,
    /// どちらにもある指摘。中身は今のもの
    pub continued: Vec<Finding>,
    pub interference: Vec<Interference>,
}

/// 干渉の候補：違反が解消した代わりに、同じ観測事実を根拠にする別の法則の違反が生じた組。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interference {
    /// 解消した違反（`法則：メッセージ`）
    pub resolved: String,
    /// 新しい違反（`法則：メッセージ`）
    pub new: String,
    pub shared_facts: Vec<FactId>,
}

impl Comparison {
    /// 基点の指摘 before と、今の指摘 now を比べる。どちらも、指摘と、保留した指摘の組。同じ指摘かは [`ComparisonKey`] で見分ける。
    /// 保留した指摘は、同じ指摘があったものとみなすのに使うだけで、結果には入れない（POL-0510-PLANNED-NAME）。
    pub fn of(base: &str, before: (&[Finding], &[DeferredFinding]), now: (&[Finding], &[DeferredFinding])) -> Comparison {
        let keys = |(findings, deferred): (&[Finding], &[DeferredFinding])| {
            findings.iter().chain(deferred.iter().map(|d| &d.finding)).map(ComparisonKey::of).collect::<BTreeSet<_>>()
        };
        let (keys_before, keys_now) = (keys(before), keys(now));
        let (before, now) = (before.0, now.0);
        let (continued, new): (Vec<Finding>, Vec<Finding>) = now.iter().cloned().partition(|f| keys_before.contains(&ComparisonKey::of(f)));
        let resolved: Vec<Finding> = before.iter().filter(|f| !keys_now.contains(&ComparisonKey::of(f))).cloned().collect();
        let interference = resolved.iter().flat_map(|gone| new.iter().filter_map(|found| Interference::between(gone, found))).collect();
        Comparison { base: base.to_string(), resolved, new, continued, interference }
    }
}

impl Interference {
    fn between(resolved: &Finding, new: &Finding) -> Option<Interference> {
        let mut shared_facts: Vec<FactId> = new.facts.iter().filter(|id| resolved.facts.contains(id)).cloned().collect();
        if resolved.law == new.law || shared_facts.is_empty() {
            return None;
        }
        shared_facts.sort();
        let text = |f: &Finding| format!("{}：{}", f.law, f.message);
        Some(Interference { resolved: text(resolved), new: text(new), shared_facts })
    }
}
