//! 要判断事項を、端末に出す文字にする。

use crate::verdict::domain::decision_point::DecisionPoint;

/// 審査・承認のときに読む形。項目の説明と鍵は出さない。
pub fn decision_points_text(points: &[DecisionPoint]) -> String {
    let mut out = String::new();
    for (i, point) in points.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n", i + 1, point.title));
        point.evidence.iter().for_each(|(name, value)| out.push_str(&format!("   {name}: {value}\n")));
        point.items.iter().for_each(|item| out.push_str(&format!("   - {}\n", item.text)));
        out.push_str(&format!("   勧める案：{}\n", point.advice));
    }
    out
}

/// 一覧の中の番号（1 から）・鍵・題名。対処を記録するときに、番号か鍵で項目を選ぶために出す。
pub fn decision_key_text(number: usize, point: &DecisionPoint) -> String {
    format!("決めること {number}　{}\n  {}\n", point.key, point.title)
}
