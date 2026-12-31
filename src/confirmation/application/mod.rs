//! 審査・承認（confirmation）のアプリケーション層。
//!
//! 案件の確認の状態は、仕様を読んでから [`project::ConfirmedProject`] を作って求める。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 工程成果物 1 つの確認の状態と方法 | `ConfirmedProject::{evaluate, is_valid, method, snapshot}`（[`project`]） |
//! | 判定に渡す値（ADR-0003-JUDGE-INPUT の「確認の状態」「確認の方法」「受容」「残した指摘」） | `ConfirmedProject::{signoff_states, signoff_methods, waiver_entries, left_findings}`（[`project`]） |
//! | 確認の回数・直しの起点・まとめる前の工程・見直しの提案 | `ConfirmedProject::{rounds_used, origin, plan_fold, check_limits}`（[`rounds`]） |
//! | 委任の状態と期限の始まり | `ConfirmedProject::{delegations, delegation_state, usable_delegation}`（[`delegation`]） |
//! | AI に任せた作業を承諾できるか | `ConfirmedProject::completion_of`（[`completing`]） |
//! | AI レビューを記録し、残っている問題を調べる | `ConfirmedProject::{record_review, review_problems}`（[`review`]） |
//! | 確認の前提の、受領証とエラー | [`readiness`] |
//! | 人の審査・承認 | [`signing`] |
//! | AI の合議 | [`paneling`] |
//! | 警告の受容 | [`waiving`] |
//! | 取り消し | [`undoing`] |
//! | 値を集めて判定を呼ぶ（sdh の中で、ここだけ）。基点との比較を含む | [`one_collector::OneCollector`] |
//! | 確認のコマンドが判定の結果を受け取る口 | [`judging::Judging`]（実際に渡すのは `OneCollector`） |
//! | git のマージの途中で、記録を合わせる | [`merging`] |
//! | CI で、範囲の中の審査・承認の記録を検査する | [`ci_records::CiRecords`] |
//! | CI で、委任の履歴（印・期限の始まり・承諾）を検査する | [`ci_delegations`] |
//! | 合議で書いた記録を、票と委任から確かめ直す | `ConfirmedProject::{panel_record_problems, is_panel_record, unreadable_record}`（[`ci_records`]） |

pub mod ci_delegations;
pub mod ci_records;
pub mod completing;
pub mod delegation;
pub mod judging;
pub mod merging;
pub mod one_collector;
pub mod paneling;
pub mod principles;
pub mod project;
pub mod readiness;
pub mod refusal;
pub mod review;
pub mod risks;
pub mod rounds;
pub mod signing;
pub mod undoing;
pub mod waiving;
