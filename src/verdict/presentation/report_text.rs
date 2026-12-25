//! 判定の結果を、人が読む文字にする。人が決めることだけを出し、未観測と仮定は件数だけにする。

use std::fmt::Write as _;

use crate::verdict::domain::comparison::Comparison;
use crate::verdict::domain::finding::{DecisionRef, Finding, Severity};
use crate::verdict::domain::report::{Report, Verdict};

/// `sdh check` の出力。
pub fn text(report: &Report) -> String {
    let mut out = format!("結果: {}\n", verdict_text(report.verdict));
    for finding in &report.findings {
        write_finding(&mut out, finding);
    }
    if let Some(comparison) = &report.comparison {
        write_comparison(&mut out, comparison);
    }
    let (unobserved, assumptions) = (report.unobserved.len(), report.assumptions.len());
    if unobserved + assumptions > 0 {
        let _ = writeln!(out, "\n未観測 {unobserved} 件、仮定 {assumptions} 件（内容は --format json で見られます）");
    }
    out
}

fn verdict_text(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Pass => "合格（pass）",
        Verdict::PassWithBoundary => "条件付きの合格（pass_with_boundary）",
        Verdict::Fail => "不合格（fail）",
    }
}

/// 指摘 1 件。受容済みの警告は人が答え終わっているので、問いを出さない。
fn write_finding(out: &mut String, finding: &Finding) {
    let place = finding.trace.first().map(|at| format!("{at}  ")).unwrap_or_default();
    let _ = writeln!(out, "\n[{}] {} {place}{}", label(finding), finding.law, finding.message);
    if !finding.question.is_empty() && !finding.is_accepted() {
        let _ = writeln!(out, "  問い: {}", finding.question);
    }
    for decision in &finding.decisions {
        let _ = writeln!(out, "  {}", decision_text(decision));
    }
}

/// 指摘の見出し。受容した警告は、見直しの期限があれば一緒に出す。
fn label(finding: &Finding) -> String {
    match &finding.waiver {
        _ if finding.severity == Severity::Error => "エラー".into(),
        None => "警告".into(),
        Some(waiver) if waiver.expired => format!("警告・受容の期限切れ（見直しの期限 {}）", waiver.until),
        Some(waiver) if waiver.until.is_empty() => "警告・受容済み".into(),
        Some(waiver) => format!("警告・受容済み（見直しの期限 {}）", waiver.until),
    }
}

fn write_comparison(out: &mut String, comparison: &Comparison) {
    let Comparison { base, resolved, new, continued, interference } = comparison;
    let _ = writeln!(out, "\n基点 {base} と比較して：解消 {} 件、新規 {} 件、継続 {} 件", resolved.len(), new.len(), continued.len());
    for pair in interference {
        let facts: Vec<&str> = pair.shared_facts.iter().map(|id| id.as_str()).collect();
        let _ = writeln!(out, "  干渉の候補：「{}」が解消し、「{}」が生じた（同じ観測事実 {}）", pair.resolved, pair.new, facts.join("・"));
    }
}

/// 設計判断を 1 行にする。選ばなかった案があれば、理由と一緒に続ける。
pub fn decision_text(decision: &DecisionRef) -> String {
    let DecisionRef { id, title, at, rejected } = decision;
    let head = format!("設計判断 {id}「{title}」（{at}）");
    if rejected.is_empty() {
        return head;
    }
    let options: Vec<String> = rejected.iter().map(|(option, reason)| format!("{option}（{reason}）")).collect();
    format!("{head}。選ばなかった案：{}", options.join("／"))
}
