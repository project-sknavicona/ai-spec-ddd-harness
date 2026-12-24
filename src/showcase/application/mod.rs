//! 資料とデモ（showcase）のアプリケーション層：デモと音声を作り、確認の資料の材料を集め、言い換えの候補を調べる。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 台本から HTML と音声を作る、台本と合っているかを確認する | [`demo::run`]・[`demo::DemoOptions`]・[`demo::DemoNotice`] |
//! | デモの直すべき点を得る（sdh status） | [`demo_problems::demo_problems`] |
//! | VOICEVOX に接続する（無ければ起動する） | [`voice::connect`] → [`ReadyEngine`](crate::showcase::domain::voice_engine::ReadyEngine) |
//! | 文を音声にする | [`voice::synthesize`]（WAV）・[`voice::synthesize_mp3`]・[`voice::wav_to_mp3`] |
//! | 文の読み（カナ）を調べる | [`voice::kana`] |
//! | 起動した VOICEVOX を停止する | [`voice::stop`]（自分が起動したもの）・[`voice::stop_remaining`]（前の sdh が残したもの） |
//! | 確認の資料の材料を集める | [`explain::collect`]。判定の結果と確認の記録は [`explain::Confirmations`] で受け取る |
//! | 確認の資料で、前回と見比べる基点を作る | [`explain_base::baseline`] |
//! | git に入っている音声を探す | [`explain::tracked_audio`] |
//! | 言い換えの候補を調べる | [`wording::load_dictionary`]・[`wording::suggestions_in`] |

pub mod demo;
pub mod demo_problems;
pub mod explain;
pub mod explain_base;
pub mod voice;
pub mod wording;
