//! 読み上げる文 1 つと、音声の名前、VOICEVOX に渡す設定。デモと確認の資料で共通に使う。

use std::sync::LazyLock;

use regex::{NoExpand, Regex};

use crate::foundation::domain::digest::sha256_hex;

/// 音声の周波数（Hz）。VOICEVOX の既定（24000）より下げて、ファイルを小さくする。
const SAMPLING_RATE: u32 = 16000;
/// 文の整え方のバージョン。[`Speech::request_text`] の結果を変えたら上げて、音声を再作成させる。
const TEXT_VERSION: &str = "say2";

/// 台本に書ける気分。値が正しいかだけを確認し、声には使わない。
pub const MOODS: [&str; 6] = ["normal", "bright", "strong", "gentle", "serious", "worried"];

/// 気分の値が正しいか。空は、書いていないものとして受け付ける。
pub fn is_mood(mood: &str) -> bool {
    mood.is_empty() || MOODS.contains(&mood)
}

/// 読み上げる文 1 つ。声・速さ・文が同じなら、同じ音声になる。
#[derive(Debug, Clone, PartialEq)]
pub struct Speech {
    /// VOICEVOX の話者（スタイル）の番号
    pub speaker: String,
    pub speed: f64,
    pub say: String,
}

impl Speech {
    /// 音声のファイル名の、拡張子を除いた部分（16 進 16 桁）。
    pub fn file_stem(&self) -> String {
        let source = format!("{}\n{}\n{TEXT_VERSION}\n{}", self.speaker, self.speed, self.say);
        sha256_hex(source.as_bytes())[..16].to_string()
    }

    /// VOICEVOX に渡す文。日本語に隣り合う空白は、読み上げに間が空くので除く。
    pub fn request_text(&self) -> String {
        let is_space = |c: char| matches!(c, ' ' | '\u{3000}');
        let is_wide = |c: char| !c.is_ascii() && !c.is_whitespace();
        let mut out = String::with_capacity(self.say.len());
        for (at, c) in self.say.char_indices() {
            if is_space(c) {
                let before = self.say[..at].trim_end_matches(is_space).chars().next_back();
                let after = self.say[at..].trim_start_matches(is_space).chars().next();
                if let (Some(before), Some(after)) = (before, after)
                    && (is_wide(before) || is_wide(after))
                {
                    continue;
                }
            }
            out.push(c);
        }
        out
    }

    /// audio_query の応答の、速さと周波数だけを変える。
    pub fn adjust_query(&self, query: &str) -> String {
        static SPEED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""speedScale"\s*:\s*[-+0-9.eE]+"#).expect("正規表現"));
        static RATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""outputSamplingRate"\s*:\s*[0-9]+"#).expect("正規表現"));
        let query = SPEED.replace(query, NoExpand(&format!("\"speedScale\":{}", self.speed)));
        RATE.replace(&query, NoExpand(&format!("\"outputSamplingRate\":{SAMPLING_RATE}"))).into_owned()
    }
}

/// audio_query の応答から、読み（カナ）を取り出す。無ければ空。
pub fn kana_of_query(query: &str) -> String {
    static KANA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""kana"\s*:\s*"((?:[^"\\]|\\.)*)""#).expect("正規表現"));
    KANA.captures(query).map(|found| unescape(&found[1])).unwrap_or_default()
}

/// JSON の文字列の `\` の書き方を、もとの文字に直す。
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
            }
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            other => out.extend(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(say: &str) -> Speech {
        Speech { speaker: "2".into(), speed: 1.0, say: say.into() }
    }

    #[test]
    fn file_stem_is_the_documented_digest() {
        // printf '2\n1\nsay2\nよみ' | sha256sum の先頭 16 桁
        assert_eq!(speech("よみ").file_stem(), sha256_hex("2\n1\nsay2\nよみ".as_bytes())[..16]);
        assert_ne!(speech("よみ").file_stem(), Speech { speed: 1.2, ..speech("よみ") }.file_stem());
    }

    #[test]
    fn spaces_next_to_japanese_are_dropped() {
        assert_eq!(speech("PC を何台も使う。Claude Code の設定").request_text(), "PCを何台も使う。Claude Codeの設定");
        assert_eq!(speech("1 分以内に\u{3000} 2 台").request_text(), "1分以内に2台");
        assert_eq!(speech(" a  b ").request_text(), " a  b ");
    }

    #[test]
    fn only_speed_and_rate_change() {
        let query = r#"{"speedScale": 1.0,"pitchScale":0.0,"outputSamplingRate":24000}"#;
        let changed = Speech { speed: 1.2, ..speech("") }.adjust_query(query);
        assert_eq!(changed, r#"{"speedScale":1.2,"pitchScale":0.0,"outputSamplingRate":16000}"#);
    }

    #[test]
    fn kana_is_unescaped() {
        assert_eq!(kana_of_query(r#"{"kana":"コ'/\u30F3\""}"#), "コ'/ン\"");
        assert_eq!(kana_of_query("{}"), "");
    }
}
