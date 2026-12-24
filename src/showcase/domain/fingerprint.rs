//! 表示のハッシュ値：資料が、どの内容から作られたかを見分ける値。

use super::materials::{StageMaterial, Verified};
use crate::foundation::domain::digest::sha256_hex;
use crate::verdict::domain::decision_point::DecisionPoint;

/// 工程成果物の表示のハッシュ値（16 進 16 桁）。要判断事項・ファイルの中身・検証の結果から求める。
pub fn fingerprint(stage: &StageMaterial) -> String {
    let mut source = stable_points(stage);
    for file in &stage.files {
        source.push_str(&format!("{}\n{}", file.path, file.text));
    }
    if let Some(verified) = &stage.verified {
        source.push_str(&verified_source(verified));
    }
    sha256_hex(source.as_bytes())[..16].to_string()
}

/// 要判断事項のうち、審査・承認の状態や、手元の状態だけで変わらないもの。
/// 前回の承認との比較（M3）、コミットしていない変更（V5）、目視の件数（F4 の根拠）は含めない。
fn stable_points(stage: &StageMaterial) -> String {
    let mut points: Vec<DecisionPoint> = stage.points.iter().filter(|p| !matches!(p.key.rule(), "M3" | "V5")).cloned().collect();
    points.iter_mut().filter(|p| p.key.rule() == "F4").for_each(|p| p.evidence.clear());
    format!("{} の審査・承認で決めること：{} 件\n{}", stage.name, points.len(), points_text(&points))
}

/// 要判断事項を、端末に出す文にする。
pub fn points_text(points: &[DecisionPoint]) -> String {
    let mut text = String::new();
    for (i, point) in points.iter().enumerate() {
        text.push_str(&format!("\n{}. {}\n", i + 1, point.title));
        point.evidence.iter().for_each(|(name, value)| text.push_str(&format!("   {name}: {value}\n")));
        point.items.iter().for_each(|item| text.push_str(&format!("   - {}\n", item.text)));
        text.push_str(&format!("   勧める案：{}\n", point.advice));
    }
    text
}

/// 検証の結果のうち、画面の内容を変えるもの。
fn verified_source(verified: &Verified) -> String {
    let mut source = format!("\nreceipt {}\n", verified.commit);
    if let Some(latest) = &verified.latest {
        source.push_str(&format!("latest {} {}\n", latest.commit, latest.at));
    }
    if let Some(receipt) = &verified.receipt {
        source.push_str(&format!("{} {}\n", receipt.dirty, receipt.at));
        receipt.results.iter().for_each(|(id, result)| source.push_str(&format!("{id}={}\n", result.name())));
        if !receipt.evidence.is_empty() {
            source.push_str(&format!("evidence {}\n", receipt.evidence.len()));
        }
        if let Some(coverage) = &receipt.coverage {
            let total = coverage.total();
            source.push_str(&format!("coverage {}/{}\n", total.hit, total.total));
        }
        if let Some(lint) = &receipt.lint {
            source.push_str(&format!("lint {} {}\n", lint.tools.join(","), lint.findings.len()));
        }
    }
    if let Some(review) = &verified.review {
        source.push_str(&format!("review {} {}\n", review.round, review.at));
    }
    source
}
