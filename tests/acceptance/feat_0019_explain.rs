//! FEAT-0019-EXPLAIN の受入テスト：確認の資料。
//! decisions・differences・receipts は、サーバーと zip を使わずに確かめられる分で、ページを、サーバーが返すものと同じ関数で作る。
//! ほかは、ビルドした sdh explain を動かして確かめる。

mod decisions;
mod differences;
#[cfg(unix)]
mod export;
#[cfg(unix)]
mod figure_audio;
#[cfg(unix)]
mod kana;
pub mod pages;
#[cfg(unix)]
mod portal;
mod receipts;
#[cfg(unix)]
pub mod running;
#[cfg(unix)]
mod server;
#[cfg(unix)]
mod stop;
// 偽のコマンド（sh のスクリプト）と偽の VOICEVOX は、デモのテストと同じものを使う
#[cfg(unix)]
#[allow(dead_code)]
#[path = "feat_0020_demo/tools.rs"]
mod tools;
#[cfg(unix)]
#[allow(dead_code)]
#[path = "feat_0020_demo/voicevox.rs"]
mod voicevox;
