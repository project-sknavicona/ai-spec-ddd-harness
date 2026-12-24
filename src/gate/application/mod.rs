//! 工程の制御（gate）のアプリケーション層：案件のファイルを読み、フックの判定をする。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 審査・承認と判定の結果を受け取る口 | [`gate_inputs::GateInputs`] |
//! | フックが見る案件（仕様は、要るときに 1 回だけ読む） | [`hook_project::HookProject`] |
//! | ツールの実行の前・後と、作業の終わりの判定 | [`tool_use::before`]・[`tool_use::after`]・[`stop::stop`] |
//! | Bash の実行の間の、書き込みと削除の検査 | [`bash_check`] |

pub mod bash_check;
pub mod gate_inputs;
pub mod hook_project;
pub mod stop;
pub mod tool_use;
