//! FEAT-0017-GATE の受入テスト：フックによる書き込みとコマンドの検査。
//! 審査・承認の状態は値で決めて渡し、フックの関数を呼ぶ。コマンドの文字列は、フックに渡すだけで実行しない。
//! 作業の終わりの検査と、工程の順のうち記録の有効・失効で決まるものは、本物の記録と判定で、入口から呼ぶ。

pub mod project;

mod after_bash;
mod commands;
mod merge;
mod response;
mod stages;
mod stop;
