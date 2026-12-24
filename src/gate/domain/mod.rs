//! 工程の制御（gate）のドメイン層：フックの入力から許可か拒否かを決める規則と、ファイルごとの約束。
//! ファイル・git・時刻には触れず、値か関数を受け取って計算する。
//!
//! | 知りたいこと | 使うもの |
//! |---|---|
//! | Claude Code がフックに渡す値と、フックの種類 | [`hook_input::HookInput`]・[`hook_input::HookEvent`] |
//! | フックの判定の結果（集約 HookDecision）と、拒否の理由の並べ方 | [`hook_decision::HookDecision`]・[`hook_decision::joined`] |
//! | Bash のコマンドの字句 | [`shell::read_commands`]・[`shell::ShellCommand`] |
//! | コマンドの書き込み先・移動先・人だけが使う sdh のコマンド | [`command_effect`] |
//! | sdh だけが書く記録への書き込みと削除の拒否 | [`record_guard`] |
//! | 工程の順による拒否 | [`stage_order::StageOrder`] |
//! | 審査・承認（confirmation）から受け取る値 | [`stage_order::ConfirmedStages`] |
//! | Bash の実行の前に残す印 | [`bash_start::BashStart`] |
//! | ファイルごとの約束（集約 FileContract） | [`file_contract::FileContract`] |
//! | 約束を渡す回数と長さ（方針 OncePerSession） | [`once_per_session::OncePerSession`] |
//! | どの変更要求の出典にもなっていない観測記録 | [`unclaimed_observation::UnclaimedObservation`] |
//!
//! 案件のファイルを読んで判定する入口は [`crate::gate::application`]、コマンドは [`crate::gate::presentation`] にある。

pub mod bash_start;
pub mod command_effect;
pub mod file_contract;
pub mod hook_decision;
pub mod hook_input;
pub mod once_per_session;
pub mod record_guard;
pub mod shell;
pub mod stage_order;
pub mod unclaimed_observation;
