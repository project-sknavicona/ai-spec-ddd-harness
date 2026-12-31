//! spec/features/FEAT-*.yaml：機能仕様（要求と受入基準）。

use super::context_map::Basis;

/// 機能仕様の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feature {
    pub format: String,
    pub id: String,
    pub title: String,
    pub purpose: String,
    pub stories: Vec<String>,
    pub status: String,
    pub requirements: Vec<Requirement>,
    pub acceptance: Vec<Acceptance>,
}

spec_form!(Feature "feature" {
    format: Required, id: Required, title: Required, purpose: Optional, stories: Optional, status: Optional,
    requirements: Required, acceptance: Required,
});

/// 要求。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Requirement {
    pub id: String,
    pub ears: String,
    pub rationale: String,
    pub basis: Vec<Basis>,
    pub touches: Option<Touches>,
    /// この要求が守る原則の ID
    pub principles: Vec<String>,
}

spec_form!(Requirement "requirement" {
    id: Required, ears: Required, rationale: Rationale, basis: Optional, touches: Optional, principles: Optional,
});

/// 要求が触れる要素。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Touches {
    pub context: String,
    pub elements: Vec<String>,
    pub flows: Vec<String>,
    pub contracts: Vec<String>,
}

spec_form!(Touches "touches" { context: Optional, elements: Optional, flows: Optional, contracts: Optional });

/// 受入基準。ID の比較には [`AcceptanceId`](super::identifier::AcceptanceId) を使う。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Acceptance {
    pub id: String,
    pub requirement: String,
    pub given: String,
    pub when: String,
    pub then: String,
}

spec_form!(Acceptance "acceptance" { id: Required, requirement: Required, given: Required, when: Required, then: Required });
