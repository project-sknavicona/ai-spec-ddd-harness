//! FEAT-0017-GATE の受入テスト：フックによる書き込みとコマンドの検査。
//! 審査・承認の状態は値で決めて渡し、フックの関数を呼ぶ。コマンドの文字列は、フックに渡すだけで実行しない。

pub mod project;

mod after_bash;
mod commands;
mod response;
mod stages;
mod stop;
