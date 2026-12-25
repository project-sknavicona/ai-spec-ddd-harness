//! 図の説明に、読み上げる文と音声の場所を付ける。

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::showcase::domain::figure_speech::{figure_speech, speech_of, unescape};
use crate::showcase::domain::materials::Materials;
use crate::showcase::domain::speech::Speech;
use crate::showcase::presentation::explain::escape::{esc, json_str};

/// 読み上げの音声 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct FigureVoice {
    /// ページから見た音声の場所（`audio/<16 桁>.wav`）
    pub path: String,
    pub speech: Speech,
}

/// 音声の URL。
fn audio_url(speech: &Speech) -> String {
    format!("/audio/{}.wav", speech.file_stem())
}

/// 読み上げる文を付けるための HTML の属性。読む文が無ければ空。
fn say_attributes(given: &Materials, say: &str) -> String {
    match figure_speech(&given.readings, say) {
        Some(speech) => format!(" data-say=\"{}\" data-a=\"{}\"", esc(&speech.say), audio_url(&speech)),
        None => String::new(),
    }
}

/// 説明の枠の 1 行。display は見せる HTML、say は読み上げる文。
pub fn line(given: &Materials, display: &str, say: &str) -> String {
    format!("<p{}>{display}</p>", say_attributes(given, say))
}

/// 文の一部。引数は [`line`] と同じ。
pub fn span(given: &Materials, display: &str, say: &str) -> String {
    format!("<span{}>{display}</span>", say_attributes(given, say))
}

/// 図の動きのデータに入れる、読み上げる文（`{"a":…,"s":…}`）。読む文が無ければ `{}`。
pub fn say_json(given: &Materials, say: &str) -> String {
    match figure_speech(&given.readings, say) {
        Some(speech) => format!("{{\"a\":{},\"s\":{}}}", json_str(&audio_url(&speech)), json_str(&speech.say)),
        None => "{}".into(),
    }
}

/// ページの図の読み上げに要る音声の一覧。サーバーは求められたときに作り、zip には書き出すときに入れる。
pub fn figure_voices(html: &str) -> Vec<FigureVoice> {
    static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| pattern(r#"data-say="([^"]*)" data-a="/(audio/[0-9a-f]{16}\.wav)""#));
    static IN_JSON: LazyLock<Regex> = LazyLock::new(|| pattern(r#"data-say=\\"([^"\\]*)\\" data-a=\\"/(audio/[0-9a-f]{16}\.wav)\\""#));
    static ITEM: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\{"a":"/(audio/[0-9a-f]{16}\.wav)","s":"([^"]*)"\}"#));
    let attributes = ATTRIBUTE.captures_iter(html).chain(IN_JSON.captures_iter(html)).map(|c| (c[2].to_string(), unescape(&c[1])));
    let items = ITEM.captures_iter(html).map(|c| (c[1].to_string(), c[2].to_string()));
    let mut seen = BTreeSet::new();
    let voices = attributes.chain(items).filter(|(path, _)| seen.insert(path.clone()));
    voices.map(|(path, say)| FigureVoice { path, speech: speech_of(&say) }).collect()
}

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("音声の正規表現は正しい")
}
