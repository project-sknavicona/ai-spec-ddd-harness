//! 保留した指摘：まだ無い名前の指摘のうち、書く工程の前なのでエラーにせず、未観測として出すもの（POL-0510-PLANNED-NAME）。

use super::finding::Finding;
use super::input::JudgeInput;
use super::law::LawOutcome;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::bundle::Stage;

/// まだ無い名前の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingName {
    /// carries が指す、どのモデルにも無い値オブジェクト
    ValueObject,
    /// コードに無い型（またはプログラム）
    Type,
}

impl MissingName {
    /// 保留が終わる工程：書く工程の、前の工程。
    fn deferred_until(self) -> Stage {
        match self {
            MissingName::ValueObject => Stage::Strategy,
            MissingName::Type => Stage::Feature,
        }
    }

    fn written_in(self) -> Stage {
        match self {
            MissingName::ValueObject => Stage::Model,
            MissingName::Type => Stage::Verify,
        }
    }

    fn reason(self) -> String {
        let confirmed = match self {
            MissingName::ValueObject => "戦略設計の審査",
            MissingName::Type => "機能仕様の確認",
        };
        format!(
            "まだ無い名前なので保留した（{confirmed}が有効になると、エラーになる）。これから作る名前か、書き間違いか、消したり変えたりした名前かは区別できない"
        )
    }
}

/// 保留した指摘 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct DeferredFinding {
    /// 保留しなければ出していたエラー
    pub finding: Finding,
    name: MissingName,
}

impl DeferredFinding {
    /// 工程 stage を確認するときは、エラーとして扱うか。変更要求は、どの書く工程よりも後とみなす。
    pub fn is_due_in(&self, stage: Stage) -> bool {
        self.name.written_in() <= stage
    }

    /// 結果に出す未観測。
    pub fn unobserved(&self) -> Unobserved {
        let Finding { law, message, trace, .. } = &self.finding;
        Unobserved::new(format!("{} {message}（{law}）", trace.join("・")), self.name.reason())
    }
}

impl LawOutcome {
    /// まだ無い名前のエラーを足す。その名前を書く工程の前なら、保留して未観測にする。
    pub fn add_missing_name(&mut self, input: &JudgeInput, name: MissingName, finding: Finding) {
        if !input.has_record(Stage::Field) || input.is_confirmed(name.deferred_until()) {
            self.findings.push(finding);
            return;
        }
        let deferred = DeferredFinding { finding, name };
        self.unobserved.push(deferred.unobserved());
        self.deferred.push(deferred);
    }
}
