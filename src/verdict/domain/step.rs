//! 仕様を書く工程（1〜4）。要素が書いてある場所から決める。

use crate::specification::domain::bundle::{Stage, stage_of_file};
use crate::specification::domain::spec::Spec;

/// 仕様を書く工程。検査範囲・戦略設計・戦術設計・機能仕様のどれか。並びは工程の順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Field = 1,
    Strategy,
    Model,
    Feature,
}

impl Step {
    /// 仕様のファイルを書く工程。工程成果物の中身でないファイル（観測記録など）は None。
    pub fn of_file(path: &str) -> Option<Step> {
        match stage_of_file(path)? {
            Stage::Field => Some(Step::Field),
            Stage::Strategy => Some(Step::Strategy),
            Stage::Model => Some(Step::Model),
            Stage::Feature => Some(Step::Feature),
            Stage::Verify | Stage::Change | Stage::Principles => None,
        }
    }

    /// 要素を書く工程。仕様に無い要素と、工程の成果物でない要素は None。
    pub fn of_element(spec: &Spec, element: &str) -> Option<Step> {
        Step::of_file(file_of_element(spec, element)?)
    }

    pub fn number(self) -> i64 {
        self as i64
    }

    pub fn title(self) -> &'static str {
        match self {
            Step::Field => "検査範囲を決める",
            Step::Strategy => "戦略設計",
            Step::Model => "戦術設計",
            Step::Feature => "機能仕様",
        }
    }

    /// 工程の成果物の名前（`strategy` など）。
    pub fn bundle(self) -> &'static str {
        match self {
            Step::Field => Stage::Field.name(),
            Step::Strategy => Stage::Strategy.name(),
            Step::Model => Stage::Model.name(),
            Step::Feature => Stage::Feature.name(),
        }
    }

    /// 番号と名前（`2 戦略設計`）。
    pub fn label(self) -> String {
        format!("{} {}", self.number(), self.title())
    }
}

/// 要素（ID・名前・`コンテキスト.名前`）が書いてある仕様のファイル。無ければ None。
pub fn file_of_element<'a>(spec: &'a Spec, element: &str) -> Option<&'a str> {
    spec.file_of(element).or_else(|| {
        let (context, name) = element.split_once('.')?;
        spec.models.iter().any(|m| m.value.context == context).then(|| spec.file_of(name))?
    })
}
