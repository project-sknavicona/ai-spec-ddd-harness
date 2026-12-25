//! 判定（verdict）のプレゼンテーション層：判定の結果を、文字・JSON・SARIF にする。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | `sdh check` の結果を人が読む文字にする | [`report_text::text`] |
//! | `sdh check --format json` の JSON にする | [`report_json::json`]（項目ごとの形は `ToJson`） |
//! | `sdh check --format sarif` の SARIF にする | [`report_sarif::sarif`] |
//! | `sdh check` の終了コード | [`exit_code`] |
//! | 設計判断を 1 行にする（約束やフックの出力でも使う） | [`report_text::decision_text`] |
//! | 影響範囲（`sdh impact`）を文字と JSON にする | [`impact::impact_text`]・[`impact::impact_json`] |
//! | 要判断事項を端末に出す文字にする | [`decision_text::decision_points_text`]・[`decision_text::decision_key_text`] |
//! | `sdh why` | [`why::why`] |
//!
//! `sdh check` の引数を読み、値を集めて判定を呼ぶ処理は、confirmation にある（ADR-0003-JUDGE-INPUT）。

pub mod decision_text;
pub mod impact;
pub mod report_json;
pub mod report_sarif;
pub mod report_text;
pub mod why;

use crate::verdict::domain::report::Verdict;

/// 合格と、条件付きの合格。
const EXIT_OK: i32 = 0;
/// 不合格か、当たる指摘が無い。
const EXIT_FAIL: i32 = 1;
/// 使い方の誤りか、検査できない状態。
const EXIT_USAGE: i32 = 2;

/// 合否に対応する終了コード。条件付きの合格も 0 にする。
pub fn exit_code(verdict: Verdict) -> i32 {
    if verdict == Verdict::Fail { EXIT_FAIL } else { EXIT_OK }
}
