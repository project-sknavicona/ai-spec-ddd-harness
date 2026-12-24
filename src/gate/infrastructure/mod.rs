//! 工程の制御（gate）のインフラストラクチャー層：フックの記録と、案件のファイルの変化を読む。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | フックの記録（`.sdh/log/`）を読み書きする | [`log_folder::LogFolder`] |
//! | 時刻より後に書かれたファイルと、削除された記録を調べる | [`project_changes::ProjectChanges`] |

pub mod log_folder;
pub mod project_changes;
