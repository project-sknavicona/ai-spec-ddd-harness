//! 集約 AcceptedRisk：人が理由を書いて容認したリスクの記録（spec/risks.yaml）。

use super::level::{LEVEL_NAMES, FindingLevel};
use crate::foundation::domain::date::is_date;
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::record_place::RISKS_FILE;

const FORMAT: &str = "sdh/risks@1";

/// 容認したリスク 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AcceptedRisk {
    /// AI レビューの指摘の summary か、合議の concerns からレベル名とコロンを除いた文
    pub content: String,
    /// この指摘のレベルまでを容認する
    pub level: String,
    /// 指摘の位置か、工程成果物の名前
    pub position: String,
    pub reason: String,
    pub by: String,
    pub at: String,
    /// 期限（YYYY-MM-DD。この日まで）。無ければ空
    pub until: String,
}

/// 同じ件かを決める鍵：内容と位置（INV-0XAY09VF-RISK-ENTRY）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RiskKey {
    pub content: String,
    pub position: String,
}

/// 容認したリスクの全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RiskRecords {
    pub format: String,
    pub risks: Vec<AcceptedRisk>,
}

crate::yaml_fields!(AcceptedRisk {
    content: "content",
    level: "level",
    position: "position",
    reason: "reason",
    by: "by",
    at: "at",
    until: "until",
});
crate::yaml_fields!(RiskRecords as "Risks" { format: "format", risks: "risks" });

impl AcceptedRisk {
    pub fn key(&self) -> RiskKey {
        RiskKey { content: self.content.clone(), position: self.position.clone() }
    }

    /// today に、期限を過ぎているか（INV-0XAY09WF-RISK-EXPIRY）。
    pub fn is_expired(&self, today: &str) -> bool {
        !self.until.is_empty() && self.until.as_str() < today
    }

    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> = vec![
            ("content", self.content.as_str().into()),
            ("level", self.level.as_str().into()),
            ("position", self.position.as_str().into()),
            ("reason", self.reason.as_str().into()),
            ("by", self.by.as_str().into()),
            ("at", self.at.as_str().into()),
        ];
        if !self.until.is_empty() {
            items.push(("until", self.until.as_str().into()));
        }
        YamlValue::map(items)
    }
}

impl RiskRecords {
    /// 読んだ記録のレベルと期限を調べる。読めない値が 1 つでもあれば、記録の全体を使わない。
    pub fn checked(self) -> Result<RiskRecords, String> {
        for risk in &self.risks {
            if FindingLevel::parse(&risk.level).is_none() {
                return Err(format!("{RISKS_FILE} を読めません: level（{}）が {LEVEL_NAMES} のどれでもありません", risk.level));
            }
            if !risk.until.is_empty() && !is_date(&risk.until) {
                return Err(format!("{RISKS_FILE} を読めません: until（{}）が YYYY-MM-DD の日付ではありません", risk.until));
            }
        }
        Ok(self)
    }

    /// 容認を足す。同じ内容と位置の前の容認は置き換える。位置と内容の順に並べる。
    pub fn replace(&mut self, risks: Vec<AcceptedRisk>) {
        let renewed: Vec<_> = risks.iter().map(AcceptedRisk::key).collect();
        self.format = FORMAT.into();
        self.risks.retain(|r| !renewed.contains(&r.key()));
        self.risks.extend(risks);
        self.risks.sort_by(|a, b| (&a.position, &a.content).cmp(&(&b.position, &b.content)));
    }

    /// 内容と位置の合う容認。
    pub fn find(&self, content: &str, position: &str) -> Option<&AcceptedRisk> {
        self.risks.iter().find(|r| one_line(&r.content) == one_line(content) && r.position == position)
    }

    pub fn remove(&mut self, content: &str, position: &str) {
        self.format = FORMAT.into();
        self.risks.retain(|r| one_line(&r.content) != one_line(content) || r.position != position);
    }

    /// today に、この指摘を容認しているか。内容と位置が合い、指摘のレベルが容認したレベル以下で、期限内。
    pub fn accepts(&self, content: &str, position: &str, level: FindingLevel, today: &str) -> bool {
        self.find(content, position).is_some_and(|r| !r.is_expired(today) && FindingLevel::parse(&r.level).is_some_and(|accepted| level <= accepted))
    }

    pub fn to_yaml(&self) -> YamlValue {
        YamlValue::map([("format", FORMAT.into()), ("risks", YamlValue::Seq(self.risks.iter().map(AcceptedRisk::to_yaml).collect()))])
    }
}

/// 一覧の 1 行に出すときの形（改行を空白にする）。取り下げは、この形で指定しても一致する。
pub fn one_line(text: &str) -> String {
    text.lines().collect::<Vec<_>>().join(" ")
}
