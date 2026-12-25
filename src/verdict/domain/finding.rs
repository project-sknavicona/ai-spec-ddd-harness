//! 指摘 1 件と、指摘を見分ける鍵。

use crate::foundation::domain::json::JsonValue;
use crate::observation::domain::fact::{Fact, Origin};

/// 観測が付けた ID を、そのまま根拠として挙げる（FLOW-0004-FACT-ID）。
type FactId = crate::observation::domain::fact::FactId;

/// ずれの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// 仕様の中の誤り
    Spec,
    /// 1 つのコンテキストの、仕様とコードのずれ
    Inner,
    /// 流れに沿った、通しのずれ
    Path,
    /// 経路によって結果が変わるずれ
    Route,
    /// 目視のファイルの誤り
    Visual,
}

impl Gap {
    pub fn name(self) -> &'static str {
        match self {
            Gap::Spec => "spec",
            Gap::Inner => "inner-gap",
            Gap::Path => "path-gap",
            Gap::Route => "route-gap",
            Gap::Visual => "visual",
        }
    }
}

/// 重大さ。並びは、結果に出す順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// 主張の強さ：何を根拠にした指摘か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// 仕様かコード解析で確認した
    Verified,
    /// 仮定に基づく
    Assumed,
    /// AI の目視に基づく
    Visual,
}

impl Strength {
    pub fn name(self) -> &'static str {
        match self {
            Strength::Verified => "verified",
            Strength::Assumed => "assumed",
            Strength::Visual => "visual",
        }
    }
}

/// 法則が見つけた違反 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// 法則の ID（案件の法則は `LAW-…`）
    pub law: String,
    pub gap: Gap,
    pub severity: Severity,
    /// 違反の度合い。何を数えるかは法則ごとに違う
    pub degree: f64,
    pub strength: Strength,
    pub message: String,
    /// 人か AI に答えてほしいこと
    pub question: String,
    /// 反例の入力と、そのときの値。流れの計算の法則だけが付ける
    pub counterexample: Option<JsonValue>,
    /// 根拠にした観測事実
    pub facts: Vec<FactId>,
    /// 位置（`ファイル:行`。行が分からなければファイルだけ）。先頭が、直す場所の第一の候補
    pub trace: Vec<String>,
    /// 当てはまる受容。エラーと、位置の無い警告には付かない
    pub waiver: Option<AppliedWaiver>,
    /// 関わる設計判断（ADR）
    pub decisions: Vec<DecisionRef>,
}

impl Finding {
    /// 仕様の中の誤りを表す指摘。度合いは 1、強さは verified。違うところは、作った後に変える。
    pub fn new(law: &str, severity: Severity, message: String, question: impl Into<String>) -> Finding {
        Finding {
            law: law.to_string(),
            gap: Gap::Spec,
            severity,
            degree: 1.0,
            strength: Strength::Verified,
            message,
            question: question.into(),
            counterexample: None,
            facts: vec![],
            trace: vec![],
            waiver: None,
            decisions: vec![],
        }
    }

    pub fn error(law: &str, message: String, question: impl Into<String>) -> Finding {
        Finding::new(law, Severity::Error, message, question)
    }

    pub fn warning(law: &str, message: String, question: impl Into<String>) -> Finding {
        Finding::new(law, Severity::Warning, message, question)
    }

    /// 位置を付ける。
    pub fn at<S: ToString>(mut self, trace: impl IntoIterator<Item = S>) -> Finding {
        self.trace = trace.into_iter().map(|at| at.to_string()).collect();
        self
    }

    /// 仕様とコードのずれとして、根拠の観測事実を付ける。位置はその出典、強さは出どころで決まる。
    pub fn based_on(mut self, fact: &Fact) -> Finding {
        self.gap = Gap::Inner;
        self.strength = if fact.origin() == Origin::Visual { Strength::Visual } else { Strength::Verified };
        self.facts = vec![fact.id().clone()];
        self.trace = vec![fact.source().to_string()];
        self
    }

    /// 受容済みか。期限を過ぎた受容は数えない。
    pub fn is_accepted(&self) -> bool {
        self.waiver.as_ref().is_some_and(|w| !w.expired)
    }
}

/// 警告に当てはまった受容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedWaiver {
    /// 見直しの期限（YYYY-MM-DD）。無ければ空
    pub until: String,
    /// 期限を過ぎたので、警告に戻っている
    pub expired: bool,
}

/// 指摘に関わる設計判断。選ばなかった案を添え、AI が同じ案を出し直さないようにする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRef {
    pub id: String,
    pub title: String,
    /// ADR の位置
    pub at: String,
    /// 選ばなかった案と、その理由
    pub rejected: Vec<(String, String)>,
}

/// 受容した警告かを見分ける鍵：法則・先頭の位置（行番号を含む）・メッセージ（FLOW-0005-WAIVER-KEY）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaiverKey {
    pub law: String,
    pub at: String,
    pub message: String,
}

impl WaiverKey {
    pub fn new(law: &str, at: &str, message: &str) -> WaiverKey {
        WaiverKey { law: law.to_string(), at: at.to_string(), message: message.to_string() }
    }

    /// 受容できる指摘の鍵。エラーと、位置の無い警告は受容できないので None（INV-0503-WAIVER-WARNING-ONLY）。
    pub fn of(finding: &Finding) -> Option<WaiverKey> {
        let at = finding.trace.first().filter(|_| finding.severity == Severity::Warning)?;
        Some(WaiverKey::new(&finding.law, at, &finding.message))
    }
}

/// 基点にもあった指摘かを見分ける鍵：法則・メッセージ・すべての位置のファイル。行番号は、前に行を足すと動くので含めない。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComparisonKey {
    pub law: String,
    pub message: String,
    pub files: Vec<String>,
}

impl ComparisonKey {
    pub fn of(finding: &Finding) -> ComparisonKey {
        let files = finding.trace.iter().map(|at| without_line(at).to_string()).collect();
        ComparisonKey { law: finding.law.clone(), message: finding.message.clone(), files }
    }
}

/// 位置から行番号を除く。最後の `:` の後が数字（符号があってもよい）で始まるときだけ、行番号とみなす。
fn without_line(at: &str) -> &str {
    match at.rsplit_once(':') {
        Some((file, line)) if line.trim_start_matches(['-', '+']).starts_with(|c: char| c.is_ascii_digit()) => file,
        _ => at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_numbers_are_dropped_from_the_comparison_key() {
        let key = |at: &str| ComparisonKey::of(&Finding::error("L", "m".into(), "").at([at, "b.yaml"])).files;
        assert_eq!(key("a.rs:3"), ["a.rs", "b.yaml"]);
        assert_eq!(key("a.rs:3"), key("a.rs:9"));
        assert_eq!(key("a:b"), ["a:b", "b.yaml"]);
    }

    #[test]
    fn only_warnings_with_a_place_have_a_waiver_key() {
        let warning = Finding::warning("L", "m".into(), "");
        assert_eq!(WaiverKey::of(&warning), None);
        assert_eq!(WaiverKey::of(&warning.clone().at(["a:1", "b:2"])), Some(WaiverKey::new("L", "a:1", "m")));
        assert_eq!(WaiverKey::of(&Finding::error("L", "m".into(), "").at(["a:1"])), None);
    }
}
