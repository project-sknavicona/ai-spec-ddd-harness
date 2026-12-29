//! 図の読み上げの文。画面の文から、聞いて分かる文を作る。

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::speech::Speech;
use crate::specification::domain::identifier::WRITTEN_NUMBER_PATTERN;

/// 図を読み上げる VOICEVOX の話者（四国めたん）。
const SPEAKER: &str = "2";
/// 画面に出す、声のクレジット。
pub const CREDIT: &str = "VOICEVOX:四国めたん";
/// 読み上げる速さ。
const SPEED: f64 = 1.1;
/// 読み上げる長さの上限（字）。長い文は、VOICEVOX が 1 回で作れないことがある。
const LONGEST: usize = 160;

/// 語と、その読み。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub word: String,
    pub kana: String,
}

/// VOICEVOX が読み誤りやすい語の読み。長い語を先に書き換えるので、この順に並べる。
const READINGS: &[(&str, &str)] = &[
    ("値オブジェクト", "あたいオブジェクト"),
    ("既定値", "きていち"),
    ("初期値", "しょきち"),
    ("最大値", "さいだいち"),
    ("最小値", "さいしょうち"),
    ("数値", "すうち"),
    ("価値", "かち"),
    ("閾値", "しきいち"),
    ("値", "あたい"),
    ("受入基準", "うけいれきじゅん"),
    ("要判断事項", "ようはんだんじこう"),
    ("通しの約束", "とおしのやくそく"),
    ("検査対象外", "けんさたいしょうがい"),
    ("手本コード", "てほんコード"),
    ("目視", "もくし"),
    ("旧版", "きゅうはん"),
    ("1件ずつ", "いっけんずつ"),
    ("下流", "かりゅう"),
];

/// 案件の読みのファイル（`語: 読み` の行）を読む。長い語を先に並べる。
pub fn parse_readings(text: &str) -> Vec<Reading> {
    let unquoted = |s: &str| s.trim().trim_matches('"').to_string();
    let lines = text.lines().filter(|line| !line.trim_start().starts_with('#'));
    let mut readings: Vec<Reading> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(word, kana)| Reading { word: unquoted(word), kana: unquoted(kana) })
        .filter(|r| !r.word.is_empty() && !r.kana.is_empty())
        .collect();
    readings.sort_by_key(|r| std::cmp::Reverse(r.word.chars().count()));
    readings
}

/// 図の説明の、読み上げる文。readings は案件の読みで、共通の読みより先に使う。1 字以下なら None。
pub fn figure_speech(readings: &[Reading], text: &str) -> Option<Speech> {
    let say = clip(spoken(readings, text));
    (say.chars().count() >= 2).then(|| speech_of(&say))
}

/// 画面に埋め込んだ読み上げる文を、図の声で読むもの。
pub fn speech_of(say: &str) -> Speech {
    Speech { speaker: SPEAKER.into(), speed: SPEED, say: say.to_string() }
}

/// HTML のエスケープを戻す。
pub fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("読み上げの正規表現は正しい")
}

/// タグ・ID・コードの名前・記号・英字だけの括弧書きを除き、読み誤りやすい語を読みに書き換える。
fn spoken(readings: &[Reading], text: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<[^>]+>"));
    static ASCII_IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"（[\x00-\x7F]*）|\([\x00-\x7F]*\)"));
    static BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"（[^（）]*）"));
    static CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9_-]+(?:[./][A-Za-z0-9_*{}-]+)+/?"));
    static ID: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?-u:\b)[A-Z][A-Z0-9]*-{WRITTEN_NUMBER_PATTERN}(?:-[0-9]+)*(?:-[A-Z][A-Z0-9]*)*(?-u:\b)")));
    static OPTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(^|\s)--?([A-Za-z])"));
    static GAP: LazyLock<Regex> = LazyLock::new(|| pattern(r"([^\x00-\x7F]|[0-9])[ \u{a0}\u{3000}]+([^\x00-\x7F]|[0-9])"));
    static SPACES: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s+"));

    let text = unescape(&TAG.replace_all(text, " "));
    let text = ASCII_IN_BRACKETS.replace_all(&text, "");
    // コードの名前を並べた括弧は、括弧ごと除く
    let text = BRACKETS.replace_all(&text, |c: &Captures| if CODE.is_match(&c[0]) { String::new() } else { c[0].to_string() });
    let text = CODE.replace_all(&text, "");
    let text = ID.replace_all(&text, "").replace("（続きは詳細）", "").replace('…', "");
    let text = OPTION.replace_all(&text, "$1$2");
    let symbols = ['"', '\'', '<', '>', '&', '\\', '✓', '⇄', '⚠', '▶', '×', '「', '」', '・'];
    let mut text = text.replace('→', "から").replace('_', " ").replace(symbols, " ");
    let project = readings.iter().map(|r| (r.word.as_str(), r.kana.as_str()));
    for (word, kana) in project.chain(READINGS.iter().copied()) {
        text = text.replace(word, kana);
    }
    // 1 回では、隣り合う空きの片方が残る
    for _ in 0..2 {
        text = GAP.replace_all(&text, "$1$2").into_owned();
    }
    SPACES.replace_all(&text, " ").trim().trim_start_matches(['、', '。']).trim().to_string()
}

/// 長い文を、文の切れ目で切る。
fn clip(say: String) -> String {
    if say.chars().count() <= LONGEST {
        return say;
    }
    let mut kept = String::new();
    for sentence in say.split_inclusive('。') {
        if kept.chars().count() + sentence.chars().count() > LONGEST {
            break;
        }
        kept.push_str(sentence);
    }
    if kept.is_empty() {
        kept = say.chars().take(LONGEST).collect();
    }
    format!("{}。続きは画面にあります。", kept.trim_end_matches('。'))
}
