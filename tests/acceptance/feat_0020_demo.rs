//! FEAT-0020-DEMO の受入テスト：台本から、デモの HTML と読み上げの音声を作る。
//! VOICEVOX・コンテナ・curl は、まねるサーバーとスクリプトを使う。本物には接続せず、利用者のフォルダーも書き換えない。

mod build;
mod chapters;
mod initial;
mod lines;
mod project;
mod script;
mod status;

// まねるコマンドがシェルスクリプトなので、Linux と macOS だけで動かす
#[cfg(unix)]
mod audio;
#[cfg(unix)]
mod connect;
#[cfg(unix)]
mod install;
#[cfg(unix)]
mod tools;
#[cfg(unix)]
mod voicevox;
