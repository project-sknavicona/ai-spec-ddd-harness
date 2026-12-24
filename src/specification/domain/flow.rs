//! spec/flows/FLOW-*.yaml：値がコンテキストを渡る流れと、通しの約束。

/// 流れの全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flow {
    pub format: String,
    pub id: String,
    pub title: String,
    pub status: String,
    pub carries: String,
    pub steps: Vec<FlowStep>,
    pub end_to_end: Vec<EndToEnd>,
    pub search: Option<FlowSearch>,
}

spec_form!(Flow "flow" {
    format: Required, id: Required, title: Required, status: Optional, carries: Required, steps: Required, end_to_end: Optional,
    search: Optional,
});

/// 流れのステップ。2 番目からは、前のステップと結ぶ関係（`via`）を書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowStep {
    pub context: String,
    pub produces: String,
    pub via: String,
}

spec_form!(FlowStep "flowstep" { context: Required, produces: Optional, via: Optional });

/// 通しの約束。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EndToEnd {
    pub id: String,
    pub statement: String,
    pub tolerance: f64,
    pub rationale: String,
}

spec_form!(EndToEnd "endtoend" { id: Required, statement: Required, tolerance: Optional, rationale: Rationale });

/// 反例を探す範囲。流れごとに変えるときに書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowSearch {
    pub seed: i64,
    pub min_lines: i32,
    pub max_lines: i32,
    pub min_value: f64,
    pub max_value: f64,
    pub trials: i32,
}

spec_form!(FlowSearch "flowsearch" {
    seed: Optional, min_lines: Optional, max_lines: Optional, min_value: Optional, max_value: Optional, trials: Optional,
});
