//! 観測（observation）のアプリケーション層。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 仕様・コード・目視を読み、観測事実と未観測を集める（検査の入力） | [`observe::observe`] |
//! | 目視を検査する。目視をする部分を求める。目視のファイルごとの件数を数える | [`visual`] |
//! | 検査範囲のコード全体のハッシュ値を求める | [`code_digest::code_digest`] |

pub mod code_digest;
pub mod observe;
pub mod visual;
