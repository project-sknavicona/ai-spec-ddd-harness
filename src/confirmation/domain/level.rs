//! 指摘のレベル：AI の指摘と気になったことが、実際に起きたときの影響の大きさ。

/// レベル名の一覧。誤りの文に使う。
pub const LEVEL_NAMES: &str = "Critical・High・Medium・Low・None";

/// 指摘のレベル。影響の小さい順に並べる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingLevel {
    /// `None`：害が無い
    Harmless,
    Low,
    Medium,
    High,
    Critical,
}

const ALL: [(&str, FindingLevel); 5] =
    [("Critical", FindingLevel::Critical), ("High", FindingLevel::High), ("Medium", FindingLevel::Medium), ("Low", FindingLevel::Low), ("None", FindingLevel::Harmless)];

impl FindingLevel {
    /// レベル名を読む。大文字小文字も、表記のとおりだけ。
    pub fn parse(name: &str) -> Option<FindingLevel> {
        ALL.iter().find(|(n, _)| *n == name).map(|(_, level)| *level)
    }

    pub fn name(self) -> &'static str {
        ALL.iter().find(|(_, level)| *level == self).map_or("None", |(name, _)| name)
    }

    /// 「レベル名とコロン（半角か全角）」で始まる文を、レベルと残りに分ける。残りは前後の空白を除く。
    pub fn split(text: &str) -> Option<(FindingLevel, &str)> {
        let (name, rest) = text.split_once([':', '：'])?;
        FindingLevel::parse(name).map(|level| (level, rest.trim()))
    }
}
