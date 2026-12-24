//! sdh explain の図の読み上げに使う、音声の名前と作り方。sdh explain のサーバーが VOICEVOX で作る（.sdh/explain/audio/。コミットしない）。

use crate::util::sha256_hex;

/// 話す速さの既定。
pub const DEFAULT_SPEED: f64 = 1.1;
/// 音声・読みの表・書き出した zip の置き場所（リポジトリの根からの相対）。
pub const DIR: &str = ".sdh/explain";

/// 音声の名前。話者・速さ・読み上げる文が同じなら同じ名前になる（作った音声を使い回す）。
pub fn audio_name(speaker: &str, speed: f64, say: &str) -> String {
    format!("audio/{}.wav", &sha256_hex(format!("{speaker}\n{speed}\n{}\n{say}", crate::voice::SAY_VERSION).as_bytes())[..16])
}

/// JSON の文字列にする（HTML の script の中に埋めるので、< も逃がす）。
pub(crate) fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '<' => o.push_str("\\u003c"),
            '>' => o.push_str("\\u003e"),
            '&' => o.push_str("\\u0026"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// 音声を作る 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceJob {
    /// 音声の名前（`audio/<16 桁>.wav`）
    pub audio: String,
    /// 話者の番号
    pub speaker: String,
    /// 話す速さ
    pub speed: f64,
    /// 字幕
    pub text: String,
    /// 読み上げる文
    pub say: String,
    /// 気分（voice::MOODS。空は normal）
    pub mood: String,
}
