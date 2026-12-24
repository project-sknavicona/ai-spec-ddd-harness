//! 値の規約（モデルの `convention` と、変換の `from`・`to`）を比べ、金額の端数処理として計算できる形にする。

use std::collections::BTreeMap;

use super::amount::{Amount, MAX_SCALE, Rounding};
use crate::foundation::domain::text::quote;

/// 規約：キーと値。計算に使うのは unit・scale・rounding・applied_at で、ほかのキーは比べるだけにする。
pub type Convention = BTreeMap<String, String>;

/// base に over を重ねた規約。over に無いキーは base の値になる。
pub fn overlaid(base: &Convention, over: &Convention) -> Convention {
    base.iter().chain(over).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// 2 つの規約で値が違うキー。片方にしか無いキーは比べず、値の前後の空白は無視する。
pub fn differing_keys(a: &Convention, b: &Convention) -> Vec<String> {
    a.iter().filter(|(k, v)| b.get(*k).is_some_and(|other| other.trim() != v.trim())).map(|(k, _)| k.clone()).collect()
}

/// 指定したキーと値を `キー: 値` の形で並べる。
pub fn described(convention: &Convention, keys: &[String]) -> String {
    let value = |key| convention.get(key).map_or("", String::as_str);
    keys.iter().map(|k| format!("{k}: {}", value(k))).collect::<Vec<_>>().join(", ")
}

/// 丸める時点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppliedAt {
    /// 明細ごとに丸めてから合計する
    PerLine,
    /// 合計してから丸める
    PerTotal,
}

/// 計算できる形にした規約。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundingRule {
    /// 通貨などの単位。無ければ空
    pub unit: String,
    pub scale: u32,
    pub rounding: Rounding,
    pub applied_at: AppliedAt,
}

impl RoundingRule {
    /// 規約を計算できる形にする。計算できなければ、その理由を返す。
    /// 桁を書いていなければ 0、丸める時点を書いていなければ合計の後とみなす。
    pub fn of(convention: &Convention) -> Result<RoundingRule, String> {
        let written = |key: &str| convention.get(key).map_or("", String::as_str);
        let rounding = match written("rounding") {
            "" => return Err("端数処理（rounding）が書かれていない".into()),
            name => Rounding::from_name(name).ok_or_else(|| format!("端数処理 {} は計算できない", quote(name)))?,
        };
        let applied_at = match written("applied_at") {
            "" | "per_total" => AppliedAt::PerTotal,
            "per_line" => AppliedAt::PerLine,
            other => return Err(format!("丸める時点 {} は計算できない", quote(other))),
        };
        let scale = match written("scale") {
            "" => 0,
            digits => scale(digits).ok_or_else(|| format!("桁 {} は計算できない（0〜{MAX_SCALE}）", quote(digits)))?,
        };
        Ok(RoundingRule { unit: written("unit").to_string(), scale, rounding, applied_at })
    }

    /// 明細から合計を求める。
    pub fn total(&self, lines: &[Amount]) -> Amount {
        match self.applied_at {
            AppliedAt::PerLine => lines.iter().map(|line| self.round(*line)).sum(),
            AppliedAt::PerTotal => self.round(lines.iter().copied().sum()),
        }
    }

    /// 1 つの金額を丸める。
    pub fn round(&self, amount: Amount) -> Amount {
        amount.round(self.scale, self.rounding)
    }
}

/// 桁。符号の付いた書き方（`+2`）も読む。
fn scale(digits: &str) -> Option<u32> {
    let n: i64 = digits.parse().ok()?;
    u32::try_from(n).ok().filter(|n| *n <= MAX_SCALE)
}
