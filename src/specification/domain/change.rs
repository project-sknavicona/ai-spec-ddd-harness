//! 変更要求（spec/changes/）・観測記録（spec/observations/）・設計判断（spec/decisions/ の先頭の YAML）。

/// 変更要求の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Change {
    pub format: String,
    pub id: String,
    pub title: String,
    pub sources: Vec<String>,
    pub kind: String,
    pub cause: String,
    pub affects: Vec<String>,
    pub rollback: String,
    pub rationale: String,
    pub story: String,
}

spec_form!(Change "change" {
    format: Required, id: Required, title: Required, sources: Required, kind: Required, cause: Optional, affects: Required,
    rollback: Optional, rationale: Rationale, story: Optional,
});

/// 観測記録の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Observation {
    pub format: String,
    pub id: String,
    pub title: String,
    pub source: String,
    pub relates_to: Vec<String>,
    pub measurements: Vec<Measurement>,
    pub note: String,
}

spec_form!(Observation "observation" {
    format: Required, id: Required, title: Required, source: Required, relates_to: Optional, measurements: Optional,
    note: Optional,
});

/// 観測記録の、測った値。`target` は目標（品質の目標か運用の項目）の ID。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measurement {
    pub target: String,
    pub value: f64,
}

spec_form!(Measurement "measurement" { target: Required, value: Required });

/// 設計判断（ADR）の先頭の YAML。`relates_to` には、関わる法則・要素・コンテキストを書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decision {
    pub format: String,
    pub id: String,
    pub title: String,
    pub relates_to: Vec<String>,
    pub rejected: Vec<RejectedOption>,
}

spec_form!(Decision "decision" { format: Required, id: Required, title: Required, relates_to: Optional, rejected: Optional });

/// 選ばなかった案と、その理由。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RejectedOption {
    pub option: String,
    pub reason: String,
}

spec_form!(RejectedOption "rejected" { option: Required, reason: Required });
