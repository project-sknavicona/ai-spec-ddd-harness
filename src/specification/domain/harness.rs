//! spec/harness.yaml：sdh コマンドの設定。

/// spec/harness.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Harness {
    pub format: String,
    pub min_tool_version: String,
    pub exclude: Vec<String>,
    pub review: Option<Review>,
}

spec_form!(Harness "harness" { format: Required, min_tool_version: Optional, exclude: Optional, review: Optional });

/// 人の確認の決まり（`review`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub solo: Option<Solo>,
    pub rework: Option<Rework>,
}

spec_form!(Review "review" { solo: Optional, rework: Optional });

/// 工程を一から見直すことを人に提案する目安（`review.rework`）。書かない項目は既定の値、0 はその目安を使わない。
/// 割合（`*_percent`）は、総数に対する百分率で書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rework {
    pub rounds: Option<i64>,
    pub max_stages: Option<i64>,
    pub diff_percent: Option<i64>,
    pub root_percent: Option<i64>,
    pub feature_percent: Option<i64>,
}

spec_form!(Rework "rework" {
    rounds: Optional, max_stages: Optional, diff_percent: Optional, root_percent: Optional, feature_percent: Optional,
});

/// 一人で通してよい条件（`review.solo`）。すべて満たす工程成果物は、承認の代わりに、書いた本人の審査で確認できる。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Solo {
    pub stages: Vec<String>,
    pub trusted: Vec<String>,
    pub always_approve: Vec<String>,
    pub max_contexts: Option<i64>,
    pub max_corrections: Option<i64>,
    pub max_rounds: Option<i64>,
}

spec_form!(Solo "solo" {
    stages: Required, trusted: Required, always_approve: Optional, max_contexts: Optional, max_corrections: Optional,
    max_rounds: Optional,
});
