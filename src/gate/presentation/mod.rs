//! 工程の制御（gate）のプレゼンテーション層：コマンドの引数と標準入力を読み、結果を表示し、終了コードを返す。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | `sdh contract` | [`contract::contract`] |
//! | `sdh hook pre-tool-use`・`post-tool-use`・`stop` | [`hook::hook`] |
//! | `sdh status` | [`status::status`] |
//! | 工程の状態を、人と AI が読む文字にする | [`status_text::status_text`] |
//! | 約束を、人と AI が読む文字にする | [`contract_text::contract_text`] |
//! | 約束を JSON にする | [`contract_json`]（`FileContract` の `ToJson`） |

pub mod contract;
pub mod contract_json;
pub mod contract_text;
pub mod hook;
pub mod status;
pub mod status_text;

/// 成功。
const EXIT_OK: i32 = 0;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;
