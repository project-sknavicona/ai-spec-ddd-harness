//! spec/laws.yaml と spec/polestars.yaml：案件だけの法則と、手本コード。

use std::collections::BTreeMap;

/// laws.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Laws {
    pub format: String,
    pub laws: Vec<ProjectLaw>,
}

spec_form!(Laws "laws" { format: Required, laws: Optional });

/// 案件の法則。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectLaw {
    pub id: String,
    pub title: String,
    pub forbid: Option<LawForbid>,
    pub rationale: String,
    pub question: String,
}

spec_form!(ProjectLaw "projectlaw" { id: Required, title: Required, forbid: Required, rationale: Rationale, question: Optional });

/// 禁じる観測事実。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LawForbid {
    pub kind: String,
    pub subject: BTreeMap<String, String>,
    pub predicate: String,
    pub object: BTreeMap<String, String>,
}

spec_form!(LawForbid "lawforbid" { kind: Required, subject: Required, predicate: Required, object: Optional });

/// polestars.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Polestars {
    pub format: String,
    pub polestars: Vec<Polestar>,
}

spec_form!(Polestars "polestars" { format: Required, polestars: Optional });

/// 手本コード。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Polestar {
    pub pattern: String,
    pub path: String,
}

spec_form!(Polestar "polestar" { pattern: Required, path: Required });
