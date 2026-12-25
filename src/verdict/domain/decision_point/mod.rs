//! 集約 DecisionPoint（要判断事項）：仕様・受領証・変更要求から決まった規則で見つけた、人が決めること。
//! 問いと根拠を示すだけで、答えは決めない（INV-0506-NOT-DECIDED）。規則は工程ごとのファイルにある。
//! 題名・根拠・勧める案の文は、詳細 FEAT-0015-DECISION にあり、対処の記録に残るので変えない。

pub mod change;
pub mod common_reason;
pub mod cross_mention;
pub mod feature;
pub mod field;
pub mod model;
mod reason_rules;
pub mod resolution_key;
mod security_words;
pub mod strategy;
pub mod verify;
pub mod wording;

use resolution_key::ResolutionKey;

/// 工程成果物を確認するときに、人が決めること 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionPoint {
    pub key: ResolutionKey,
    pub kind: DecisionKind,
    /// 問い。`…` で囲んだ部分は、仕様に書いた値
    pub title: String,
    /// 勧める案
    pub advice: String,
    /// 根拠の名前と値。値は複数行のことがある
    pub evidence: Vec<(String, String)>,
    pub items: Vec<DecisionItem>,
    /// 仕様や記録の、どこから見つけたか
    pub source: String,
    /// 判断するときに読む資料
    pub materials: Vec<Material>,
}

/// 問いの対象になるもの 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionItem {
    pub text: String,
    /// 理由や出典などの説明。複数行のことがある。端末には出さない。無ければ空
    pub note: String,
}

/// 人が決める理由の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionKind {
    /// 正解が仕様とコードの外にある
    Outside,
    /// 正しい案が複数ある
    Choice,
    /// sdh が検査していない
    Unobserved,
    /// 判定の基準を変える
    Criterion,
}

/// 判断するときに読む資料。画面のどこに置くかは、資料を表示する側が決める。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Material {
    /// 設計判断（ADR）の ID
    Decision(String),
    /// AI の目視の結果
    VisualResults,
    /// context-map.yaml の原文
    ContextMap,
}

impl DecisionPoint {
    /// 根拠・一覧・資料の無い要判断事項。あれば、後から足す。
    fn new(rule: &str, place: &str, kind: DecisionKind, source: &str, title: String, advice: &str) -> DecisionPoint {
        DecisionPoint {
            key: ResolutionKey::new(rule, place),
            kind,
            title,
            advice: advice.to_string(),
            evidence: vec![],
            items: vec![],
            source: source.to_string(),
            materials: vec![],
        }
    }

    fn evidence(mut self, name: &str, value: impl Into<String>) -> DecisionPoint {
        self.evidence.push((name.to_string(), value.into()));
        self
    }

    fn items(mut self, items: Vec<DecisionItem>) -> DecisionPoint {
        self.items = items;
        self
    }

    fn materials(mut self, materials: Vec<Material>) -> DecisionPoint {
        self.materials = materials;
        self
    }
}

impl DecisionItem {
    fn new(text: impl Into<String>, note: impl Into<String>) -> DecisionItem {
        DecisionItem { text: text.into(), note: note.into() }
    }
}
