//! 方針 RemainingRisk：AI が許容しなかった指摘のうち、容認していないものを集める（POL-0XAY68HT-REMAINING-RISK）。

use super::project::ConfirmedProject;
use crate::confirmation::domain::delegation::{DelegationState, is_not_after};
use crate::confirmation::domain::level::FindingLevel;
use crate::confirmation::domain::risk::{AcceptedRisk, RiskRecords};
use crate::foundation::infrastructure::clock::today;
use crate::specification::domain::bundle::bundle_names;
use crate::verdict::domain::confirmed::LeftFindingAnswer;

/// 容認していない、Medium 以上の指摘。
#[derive(Debug, Clone, PartialEq)]
pub struct RemainingRisk {
    pub level: FindingLevel,
    pub content: String,
    pub position: String,
    /// 指摘のある記録の日時
    pub at: String,
}

/// 残るリスクと、容認済みのリスク。
#[derive(Debug, Clone, Default)]
pub struct RiskReport {
    pub remaining: Vec<RemainingRisk>,
    /// レベルの無い指摘と気になったことの数
    pub unleveled: usize,
    pub accepted: Vec<AcceptedRisk>,
    /// spec/risks.yaml を読めない理由。読めないときは、容認したリスクは無いものとする
    pub unreadable: Option<String>,
    today: String,
}

/// コマンドに貼れる、シェルの引用。
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// 一覧の 1 行に出すために、改行を空白にする。
fn one_line(text: &str) -> String {
    text.lines().collect::<Vec<_>>().join(" ")
}

/// 容認したリスク 1 件の表示。
pub fn risk_line(risk: &AcceptedRisk, today: &str) -> String {
    let until = if risk.until.is_empty() { "なし".to_string() } else { risk.until.clone() };
    let expired = if risk.is_expired(today) { "（期限切れ）" } else { "" };
    format!(
        "  - [{}] {}\n      位置: {}　理由: {}　容認した人: {}　日時: {}　期限: {until}{expired}",
        risk.level,
        one_line(&risk.content),
        risk.position,
        one_line(&risk.reason),
        risk.by,
        risk.at
    )
}

impl RiskReport {
    /// 残るリスクと、読めない記録の表示。無ければ空。status では容認するコマンドを添え、承諾の前ではレベルの無い指摘の数を添える。
    pub fn remaining_lines(&self, for_status: bool) -> Vec<String> {
        let mut lines = vec![];
        if let Some(reason) = &self.unreadable {
            lines.push(format!("容認したリスクの記録を読めないので、容認したものは無いとして示します（{reason}）"));
        }
        if !self.remaining.is_empty() {
            lines.push("残っているリスク（AI が許容しなかった、レベル Medium 以上で容認していないもの）：".into());
        }
        for risk in &self.remaining {
            let level = risk.level.name();
            lines.push(format!("  - [{level}] {}\n      位置: {}　記録の日時: {}", one_line(&risk.content), risk.position, risk.at));
            if for_status {
                lines.push(format!(
                    "      容認するなら: sdh accept --risk {} --at {} --level {level} --reason <理由>",
                    shell_quote(&risk.content),
                    shell_quote(&risk.position)
                ));
            }
        }
        if !for_status && self.unleveled > 0 {
            lines.push(format!("指摘のレベルの無い指摘と気になったことが {} 件あります（一覧には出しません）", self.unleveled));
        }
        lines
    }

    /// 容認済みのリスクの表示。無ければ空。
    pub fn accepted_lines(&self) -> Vec<String> {
        if self.accepted.is_empty() {
            return vec![];
        }
        let mut lines = vec!["容認済みのリスク：".to_string()];
        lines.extend(self.accepted.iter().map(|risk| risk_line(risk, &self.today)));
        lines
    }
}

/// 指摘 1 件。level が無ければ、数だけを数える。
struct Found {
    level: Option<FindingLevel>,
    content: String,
    position: String,
    at: String,
}

impl ConfirmedProject<'_> {
    /// 工程成果物ごとの、いちばん新しい AI レビューと合議の記録から、残るリスクを集める。
    /// since があれば、その日時以後の記録だけにする。
    pub fn risk_report(&self, since: Option<&str>) -> RiskReport {
        let (records, unreadable) = match self.records.risks() {
            Ok(records) => (records, None),
            Err(reason) => (RiskRecords::default(), Some(reason)),
        };
        let today = today();
        let mut report = RiskReport { unreadable, today: today.clone(), ..RiskReport::default() };
        for found in self.declined(since) {
            let Some(level) = found.level else {
                report.unleveled += 1;
                continue;
            };
            if level >= FindingLevel::Medium && !records.accepts(&found.content, &found.position, level, &today) {
                report.remaining.push(RemainingRisk { level, content: found.content, position: found.position, at: found.at });
            }
        }
        report.remaining.sort_by_key(|risk| std::cmp::Reverse(risk.level));
        report.accepted = records.risks;
        report
    }

    /// 残るリスクを示す対象の始まり：いちばん新しい委任の作業が終わっていなければ、その作業のいちばん古い委任の日時。
    pub fn open_work_since(&self) -> Option<String> {
        let records = self.delegations().ok()?;
        let latest = records.latest()?;
        let state = self.state_in(&records);
        if !matches!(state, DelegationState::Active | DelegationState::Awaiting(_) | DelegationState::Expired(_)) {
            return None;
        }
        let work = records.unfinished_works().into_iter().find(|work| work.newest() == latest);
        Some(work.map_or_else(|| latest.at.clone(), |work| work.oldest().at.clone()))
    }

    /// 対応していないか、直さないとした指摘と、合議の気になったこと。
    fn declined(&self, since: Option<&str>) -> Vec<Found> {
        let is_target = |at: &str| since.is_none_or(|since| is_not_after(since, at));
        let mut found = vec![];
        for bundle in bundle_names(&self.loaded.spec) {
            let name = bundle.to_string();
            if let Some(review) = self.records.review(&bundle).ok().flatten().filter(|r| is_target(&r.at)) {
                let left = review.left().map(|(_, finding)| finding);
                for finding in left.filter(|f| matches!(f.answer(), LeftFindingAnswer::Open | LeftFindingAnswer::Declined)) {
                    let position = if finding.at.is_empty() { name.clone() } else { finding.at.clone() };
                    found.push(Found { level: FindingLevel::parse(&finding.level), content: finding.summary.trim().into(), position, at: review.at.clone() });
                }
            }
            if let Some(panel) = self.records.panel(&bundle).ok().flatten().filter(|p| is_target(&p.at)) {
                for concern in panel.votes.iter().flat_map(|vote| &vote.concerns) {
                    let (level, content) = FindingLevel::split(concern).map_or((None, concern.trim()), |(level, rest)| (Some(level), rest));
                    found.push(Found { level, content: content.into(), position: name.clone(), at: panel.at.clone() });
                }
            }
        }
        found
    }
}
