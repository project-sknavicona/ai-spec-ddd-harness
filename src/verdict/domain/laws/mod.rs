//! 組み込みの法則。1 つの関数が 1 つの法則で、[`JudgeInput`](super::input::JudgeInput) を読んで
//! [`LawOutcome`](super::law::LawOutcome) を返す（ほかの法則の指摘を読む [`polestar`] だけは違う）。実行する順と ID は [`super::law`] にある。

pub mod ac_test;
pub mod blur;
pub mod code_dependency;
pub mod code_name;
pub mod contract_version;
pub mod detail;
pub mod environment;
pub mod external;
pub mod external_fields;
mod flow_index;
pub mod flow_matching;
pub mod flow_through;
pub mod form_problem;
pub mod live_change;
mod live_element;
pub mod polestar;
pub mod principle_unchecked;
pub mod project_law;
pub mod route_consistent;
pub mod stale;
pub mod state;
pub mod threshold;
