//! 審査・承認（confirmation）のプレゼンテーション層：コマンドの引数を読み、人に尋ね、結果を表示し、終了コードを返す。
//!
//! どの関数も、サブコマンドの名前より後ろの引数と、[`console::Console`] を受け取る。
//! 人の端末かの確認と判定の結果は、どちらも引数で受け取る。実際の確認は
//! [`crate::confirmation::infrastructure::human_terminal::check_human`]、判定は [`crate::confirmation::application::judging::Judging`] を渡す。
//! 基点との比較などが要る `check`・`impact`・`why` は、[`crate::confirmation::application::one_collector::OneCollector`] を受け取る。
//!
//! | コマンド | 関数 | 人の端末 | 判定 |
//! |---|---|---|---|
//! | `sdh examine`・`sdh approve` | [`sign::sign`] | 要る | 要る |
//! | `sdh accept` | [`accept::accept`] | 要る | 要る |
//! | `sdh undo` | [`undo::undo`] | 要る | — |
//! | `sdh restart` | [`restart::restart`] | 要る | — |
//! | `sdh delegate` | [`delegate::delegate`] | 要る | — |
//! | `sdh complete` | [`complete::complete`] | 要る | — |
//! | `sdh resolve` | [`resolve::resolve`] | — | 要る |
//! | `sdh review` | [`review::review`] | — | — |
//! | `sdh panel` | [`panel::panel`] | — | 要る |
//! | `sdh check` | [`check::check`] | — | 要る |
//! | `sdh impact` | [`impact::impact`] | — | 要る |
//! | `sdh env list` | [`env_list::list`] | — | — |
//! | `sdh why` | [`why::why`]（表示は verdict） | — | 要る |
//! | `sdh merge-records` | [`merge_records::merge_records`] | — | — |
//! | `sdh ci signoffs` | [`ci::ci`] | — | — |

pub mod accept;
pub mod check;
pub mod ci;
pub mod complete;
pub mod console;
pub mod content;
pub mod delegate;
pub mod env_list;
pub mod impact;
pub mod merge_records;
pub mod panel;
pub mod resolve;
pub mod restart;
pub mod review;
pub mod sign;
mod sign_sheet;
pub mod undo;
pub mod why;

/// 成功。
const EXIT_OK: i32 = 0;
/// 人がやめたか、決まりによって確認できない。
const EXIT_FAIL: i32 = 1;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;

/// どのコマンドにもある、案件のルートを渡すオプションの説明。
const ROOT_HELP: &str = "リポジトリの根";
/// `--today` の説明。
const TODAY_HELP: &str =
    "今日の日付（YYYY-MM-DD）。受容の見直しの期限を過ぎたかを、この日付と比較する。渡さなければ確認せず、未観測として出す";
