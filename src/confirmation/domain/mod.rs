//! 審査・承認（confirmation）のドメイン層：確認の記録の形と、記録の規則。
//! ファイル・git・時刻・端末には触れず、値か関数を受け取って計算する。
//!
//! | 知りたいこと | 使うもの |
//! |---|---|
//! | 審査・承認の記録（集約 Signoff）、工程のもとからの確認の種類、記録のファイルの場所 | [`signoff::Signoff`]・[`signoff::kind_of_stage`]・[`signoff::record_file`] |
//! | 確認の状態（まだ・有効・失効）と、承認と審査のどちらの記録で決めるか | [`signoff::Evaluated`]・[`signoff::Standing`]・[`signoff::Stale`]・[`signoff::choose_record`] |
//! | 確認の方法（審査・承認・一人で通す）と、承認が要る理由 | [`solo::Method`] |
//! | 確認の回数の数え方 | [`round::Round`]・[`round::rounds_used`]・[`round::COUNTED_STAGES`] |
//! | 前の工程をまとめて確認できるか（方針 FoldEarlier） | [`fold_earlier::FoldEarlier`] |
//! | 見直しの記録（集約 Restart） | [`restart::Restart`]・[`restart::RestartRecords`] |
//! | 見直しを提案する目安と、前回の確認からの変更の量 | [`restart_proposal::Limits`]・[`restart_proposal::Confirming`]・[`change_amount::ChangeAmount`] |
//! | 行ごとの差分 | [`line_diff::LineDiff`] |
//! | 警告の受容の記録（集約 Waiver） | [`waiver::Waiver`]・[`waiver::WaiverRecords`] |
//! | 容認したリスクの記録（集約 AcceptedRisk）と、指摘のレベル | [`risk::AcceptedRisk`]・[`risk::RiskRecords`]・[`level::FindingLevel`] |
//! | 要判断事項への対処の記録（集約 Resolution） | [`resolution::Resolution`]・[`resolution::ResolutionRecords`]（項目の鍵は verdict の `ResolutionKey`） |
//! | AI レビューの記録（集約 Review）と、残した指摘 | [`review::Review`]・[`review::ReviewFinding`]・[`review::required_reviewers`] |
//! | 委任の記録（集約 Delegation）と、委任の状態 | [`delegation::Delegation`]・[`delegation::DelegationRecords`]・[`delegation::DelegationState`] |
//! | 同じ作業の、まだ終わっていない委任 | [`delegation::Work`] |
//! | 合議の票と記録（集約 Panel） | [`panel::Panel`]・[`panel::Tally`] |
//! | 取り消す確認と、戻す先 | [`undo::UndoPlan`]・[`undo::newest`]・[`undo::previous_version`] |
//! | git のマージで両側が変えた記録の合わせ方（方針 RecordMerge） | [`record_merge::RecordMerge`] |
//! | CI で検査する記録の規則のうち、値だけで決まるもの | [`ci_record`] |
//! | 人が同じか（方針 SamePerson） | [`same_person::SamePerson`] |
//!
//! 記録を読んで状態を求める入口は [`crate::confirmation::application`]、コマンドは [`crate::confirmation::presentation`] にある。

pub mod change_amount;
pub mod ci_record;
pub mod delegation;
pub mod fold_earlier;
pub mod level;
pub mod line_diff;
pub mod panel;
pub mod principle;
pub mod record_merge;
pub mod resolution;
pub mod restart;
pub mod restart_proposal;
pub mod review;
pub mod risk;
pub mod round;
pub mod same_person;
pub mod signoff;
pub mod solo;
pub mod undo;
pub mod waiver;
