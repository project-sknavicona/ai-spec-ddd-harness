//! 集約 HookDecision：フックの判定の結果。

use super::file_contract::FileContract;

/// 理由に並べる件数の上限。
const LISTED: usize = 5;

/// フックの判定の結果。拒否には必ず理由がある（INV-0701-DENY-REASON）。
/// 許可という結果は無い。拒否しないときの許可の確認は、Claude Code に任せる。
#[derive(Debug, Clone, PartialEq)]
pub enum HookDecision<'a> {
    /// 何も返さない
    Silent,
    /// 拒否せず、書くファイルの約束を渡す
    HandOver(Box<FileContract<'a>>),
    /// 拒否するか、直しを求める。値は、AI に伝える理由
    Refuse(String),
}

impl HookDecision<'_> {
    /// 理由があれば拒否し、無ければ何も返さない。
    pub fn refuse_if<'a>(reason: Option<String>) -> HookDecision<'a> {
        reason.map_or(HookDecision::Silent, HookDecision::Refuse)
    }
}

/// 理由の一覧を 1 つの文にする。多ければ、始めの 5 件と残りの件数にする。
pub fn joined(mut reasons: Vec<String>) -> String {
    let rest = reasons.len().saturating_sub(LISTED);
    if rest > 0 {
        reasons.truncate(LISTED);
        reasons.push(format!("ほか {rest} 件"));
    }
    reasons.join("／")
}
