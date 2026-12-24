//! 審査・承認（confirmation）のインフラストラクチャー層。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 確認の記録（spec/ の審査・承認・受容・対処・レビュー・合議・委任・見直し）を読み書きする | [`record_files::RecordFiles`] |
//! | 記録の、git の履歴にある前の版を取り出す | [`record_history::previous_record`] |
//! | 人の端末から実行されているかを確認する | [`human_terminal::check_human`] |

pub mod human_terminal;
pub mod record_files;
pub mod record_history;
