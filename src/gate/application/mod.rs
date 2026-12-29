//! 工程の制御（gate）のアプリケーション層：案件のファイルを読み、フックの判定をし、工程の状態を求める。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 審査・承認と判定の結果を受け取る口 | [`gate_inputs::GateInputs`]。confirmation から受け取る実装は [`confirmed_inputs`] |
//! | フックが見る案件（仕様は、要るときに 1 回だけ読む） | [`hook_project::HookProject`] |
//! | git のマージの途中の状態（記録の決まった内容・衝突したファイル） | [`merge_state::MergeState`] |
//! | ツールの実行の前・後と、作業の終わりの判定 | [`tool_use::before`]・[`tool_use::after`]・[`stop::stop`] |
//! | 工程の状態（方針 StatusReads。`sdh status`） | [`status_reads::StatusReads`] |
//! | Bash の実行の間の、書き込みと削除の検査 | [`bash_check`] |

pub mod bash_check;
pub mod confirmed_inputs;
pub mod gate_inputs;
pub mod hook_project;
pub mod merge_state;
pub mod status_reads;
pub mod stop;
pub mod tool_use;
