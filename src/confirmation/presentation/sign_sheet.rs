//! 審査・承認のときに、質問の前に示す文。人が決めることだけを示す。

use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::readiness::{RelatedFindings, finding_text};
use crate::confirmation::application::signing::Signing;
use crate::confirmation::domain::review::{Review, ReviewFinding};
use crate::specification::domain::bundle::BundleName;
use crate::verdict::domain::confirmed::LeftFindingAnswer;
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::report::Report;
use crate::verdict::presentation::decision_text::decision_points_text;

/// 示す文のもとになる値。
pub struct SignSheet<'a> {
    pub project: &'a ConfirmedProject<'a>,
    pub signing: &'a Signing,
    pub report: &'a Report,
    pub findings: &'a RelatedFindings<'a>,
    pub points: &'a [DecisionPoint],
    /// 変更要求で、受領証を検査しなかった理由
    pub receipt_unchecked: Option<&'a str>,
}

/// 見出しと、`  - ` で並べた項目。項目が無ければ空。
fn section(title: &str, items: impl IntoIterator<Item = String>) -> String {
    let lines: String = items.into_iter().map(|item| format!("  - {item}\n")).collect();
    if lines.is_empty() { lines } else { format!("\n■ {title}\n{lines}") }
}

impl SignSheet<'_> {
    /// 内容の差分より前に出す文。
    pub fn text(&self) -> String {
        let Signing { bundle, kind, .. } = self.signing;
        let mut text = format!("{bundle} の{}\n", kind.text());
        if !self.points.is_empty() {
            text += "\n■ 要チェック項目（sdh コマンドの規則が見つけた、人が決めること）\n";
            text += &decision_points_text(self.points);
        }
        if !self.findings.warnings.is_empty() {
            text += "\n■ 決めること\n";
            text.extend(self.findings.warnings.iter().map(|finding| warning_text(finding)));
        }
        text += &section("仮定（sdh コマンドはこれを前提に判定しています）", self.report.assumptions.iter().cloned());
        let unobserved = self.report.unobserved.iter().map(|u| format!("{}：{}", u.what, u.reason));
        text += &section("未観測（sdh コマンドが検査していないか、判定をまだ決めていないもの）", unobserved);
        text += &section("受領証で検査していないこと", self.receipt_unchecked.map(str::to_string));
        if self.signing.is_solo {
            text += "\n■ 一人で通す（書いた人以外の承認の代わりに、あなたの審査で確認します）\n";
            text += &self.project.records.review(bundle).ok().flatten().map(|review| review_text(&review)).unwrap_or_default();
        }
        text + &self.fold_text() + &self.limits_text()
    }

    /// まとめて確認する前の工程。
    fn fold_text(&self) -> String {
        let used = |stage| {
            format!("{}（これまで {} 回確認した。まとめても回数は増えない）", BundleName::of_stage(stage), self.project.rounds_used(stage))
        };
        let title = "まとめて確認する前の工程（確認した回数が目安に達しているので、この確認にまとめます）";
        section(title, self.signing.folded_stages().into_iter().map(used))
    }

    /// 確認の回数と変更の量。目安を超えていれば、見直しの提案も出す。
    fn limits_text(&self) -> String {
        let bundle = &self.signing.bundle;
        let checked = self.project.check_limits(bundle, &self.signing.folded_stages());
        if checked.is_empty() {
            return String::new();
        }
        let lines: String = checked.iter().map(|limit| format!("  {}\n", limit.line())).collect();
        let mut text = format!("\n■ 確認の回数と変更の量\n{lines}");
        if checked.iter().any(|limit| limit.is_over) {
            let from = self.project.origin().map_or_else(|| bundle.clone(), BundleName::of_stage);
            text += &format!(
                "  → 目安を超えています。このまま確認するほかに、工程を一から見直すこともできます（sdh restart {from} --reason <理由>。直しの起点は {from}。別の工程からも始められる）。見直すと、その工程から後の回数は 0 になります\n"
            );
        }
        text
    }
}

fn warning_text(finding: &Finding) -> String {
    let deadline = deadline_text(finding);
    let label = match &finding.waiver {
        Some(waiver) if waiver.expired => format!("警告・受容の期限切れ{deadline}"),
        Some(_) => return format!("  [受容済み{deadline}] {}\n", finding_text(finding)),
        None => "警告".to_string(),
    };
    format!("  [{label}] {}\n    問い: {}\n", finding_text(finding), finding.question)
}

/// 受容に見直しの期限があれば、「（見直しの期限 2027-03-31）」を返す。無ければ空。
pub fn deadline_text(finding: &Finding) -> String {
    let deadline = finding.waiver.as_ref().map(|w| w.until.as_str()).filter(|until| !until.is_empty());
    deadline.map(|until| format!("（見直しの期限 {until}）")).unwrap_or_default()
}

/// AI レビューの回数と、直さずに残した指摘。
fn review_text(review: &Review) -> String {
    let names = review.reviews.iter().map(|r| r.reviewer.as_str()).collect::<Vec<_>>().join("・");
    let left: String = review.left().map(|(reviewer, finding)| left_finding_text(reviewer, finding)).collect();
    let left = if left.is_empty() { "  直さずに残した指摘はありません\n".to_string() } else { left };
    format!("  AI レビュー：{} 回目。{names}\n{left}", review.round)
}

fn left_finding_text(reviewer: &str, finding: &ReviewFinding) -> String {
    let label = if finding.answer() == LeftFindingAnswer::FalsePositive { "指摘の誤りとした" } else { "直さないとした" };
    let at = if finding.at.is_empty() { String::new() } else { format!(" {}", finding.at) };
    format!("  [{label}] {reviewer}{at} {}\n    理由: {}\n", finding.summary, finding.reason)
}
