//! 資料とデモ（showcase）のインフラストラクチャー層：VOICEVOX・コンテナ・ネットワーク・プロセスを扱う。
//! sdh の中で、VOICEVOX とネットワークに接続するのは、ここだけにする。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | VOICEVOX の Web API を呼ぶ | [`voicevox_api::version`]・[`voicevox_api::audio_query`]・[`voicevox_api::synthesis`] |
//! | コンテナで VOICEVOX を起動・停止する | [`container_runtime::usable_runtimes`]・[`container_runtime::Runtime`] |
//! | 公式の VOICEVOX ENGINE をこの PC に入れて、起動・停止する | [`engine_install::EngineFolder`] |
//! | 時間のかかる処理を、途中の状況を出しながら待つ | [`progress::run`]・[`progress::wait_until`] |
//! | WAV を MP3 にする | [`mp3::from_wav`] |
//! | 環境変数などを読む | [`voice_environment::current`] |
//!
//! 接続先を探して起動するまでの手順は、[`crate::showcase::application::voice`] にある。

pub mod container_runtime;
pub mod engine_install;
pub mod mp3;
pub mod progress;
pub mod voice_environment;
pub mod voicevox_api;
