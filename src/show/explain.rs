//! 解説の台本。台本は AI が書き、sdh コマンドは形だけを確かめて、再生の仕組みに渡す。
//!
//! 置き場所は `.sdh/explain/<工程成果物>.yaml`（`:` は `-` にする。例 `.sdh/explain/change-CHG-0003.yaml`）。台本はコミットする。
//!
//! ```yaml
//! format: sdh/explain@1
//! bundle: field
//! fingerprint: 0123456789abcdef  # 台本を書いたときの本文の指紋（sdh explain --targets）。本文が変わったら台本は古い
//! voices:                        # 話す人。credit は音声の利用規約が求める表記
//!   z: { name: ミル, speaker: 2, credit: "VOICEVOX:四国めたん", image: "sdh:miru" }
//! steps:                         # 上から順に読み上げる
//!   - { target: field-scope, who: z, text: 検査するフォルダーから説明します。 }
//! ```
//!
//! - `base` は任意。変える前と比べる基点（git のコミット）。書くと、本文に「足した・変えた・消した」の印が付き、
//!   台本はその印（変更の概要 diff、変える前 old-…、消した del-…）も指せる。変更の解説（change:<ID>）で書く。
//! - `fingerprint` が今の本文の指紋と違えば、台本は古いのでエラー（YAML を直したら、台本も書き直す）。
//! - `target` は、`sdh explain --targets` が出す本文の場所の id。本文に無い id はエラー。
//! - `say` は任意。読み上げる文を字幕と変えるとき（読み違いを避けるとき）に書く。字幕（text）は本文と同じ表記で書き、
//!   漢数字の数（「四百二十四」など）はエラー（読み方は say に書く）。
//! - 実装と検証（verify）では、合否・受領証を言うセリフは、検証の結果（verify-…）か要約の機能仕様の行（sum-…）を指す。
//! - 字幕の 2 桁以上の数は、指す場所の本文にあること（number_problems）。
//! - `speaker`（VOICEVOX の話者の番号）がある人は、音声で話す。音声には `credit` が要る（画面に常に出す）。
//!   `speed` は話す速さ（既定 1.1）。
//! - `image` は任意。立ち絵の画像（リポジトリの根からの相対パス）。無ければ、名前の頭文字の丸で話す人を示す。
//!   `sdh:miru`（説明役のミル）・`sdh:toi`（聞き役のトイ）は、sdh に組み込みのマスコット（sdh のオリジナル）。
//!   ほかの画像はプラグインに同梱しない。利用規約で使ってよいものを、利用者が置く。
//! - 音声は台本に書かない。sdh explain のサーバーが、話者・速さ・読み上げる文から名前を決めて、手元で作る（.sdh/explain/audio/。コミットしない）。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::util::{join, sha256_hex};
use crate::yaml::{self, Kind, Node};

pub const FORMAT: &str = "sdh/explain@1";
/// 1 つのセリフの長さの上限（文字数）。長いと、字幕が読み切れない。
pub const MAX_TEXT: usize = 120;
/// 話す速さの既定。
pub const DEFAULT_SPEED: f64 = 1.1;
/// 台本の置き場所（リポジトリの根からの相対）。
pub const DIR: &str = ".sdh/explain";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Voice {
    pub name: String,
    pub credit: String,
    /// 音声合成の話者の番号（VOICEVOX の speaker）。無ければ字幕だけ
    pub speaker: String,
    /// 話す速さ
    pub speed: f64,
    /// 立ち絵の画像（リポジトリの根からの相対パス。無ければ名前の頭文字の丸を出す）
    pub image: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub target: String,
    pub who: String,
    pub text: String,
    /// 読み上げる文（say があればそれ、無ければ text）
    pub say: String,
    /// 気分（読み上げの感情。voice::MOODS。空は normal）
    pub mood: String,
    /// 音声の名前（`audio/<16 桁>.wav`。話者が無ければ空）。台本には書かず、sdh コマンドが決める
    pub audio: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Explain {
    pub bundle: String,
    /// 変える前と比べる基点（git のコミット。変更の解説で使う。無ければ空）
    pub base: String,
    pub voices: BTreeMap<String, Voice>,
    pub steps: Vec<Step>,
}

/// 工程成果物の台本の場所。
pub fn script_path(root: &Path, bundle: &str) -> PathBuf {
    join(root, &format!("{DIR}/{}.yaml", bundle.replace(':', "-")))
}

/// 音声の名前。話者・速さ・気分・読み上げる文が同じなら同じ名前になる（作った音声を使い回す）。
/// 抑揚の決め方の版（voice::TONE_VERSION）も入れるので、決め方を変えると作り直す。
pub fn audio_name(speaker: &str, speed: f64, mood: &str, say: &str) -> String {
    let mood = if mood.is_empty() { "normal" } else { mood };
    format!("audio/{}.wav", &sha256_hex(format!("{speaker}\n{speed}\n{}\n{mood}\n{say}", crate::voice::TONE_VERSION).as_bytes())[..16])
}

fn s(n: &Node, key: &str) -> String {
    n.get(key).filter(|v| v.kind == Kind::Scalar).map(|v| v.value.clone()).unwrap_or_default()
}

/// 台本を読み、形を確かめる。fingerprint は今の本文の指紋、targets は本文の場所の id。問題はすべて集めて返す。
pub fn load_explain(path: &Path, bundle: &str, fingerprint: &str, targets: &BTreeSet<String>) -> Result<Explain, Vec<String>> {
    let text = std::fs::read_to_string(path).map_err(|e| vec![format!("{} を読めません: {e}", path.display())])?;
    parse_explain(&text, bundle, fingerprint, targets)
}

/// 台本に書いた基点（base）。形を確かめる前に、指せる場所を決めるために読む。
pub fn script_base(text: &str) -> String {
    match yaml::parse(text) {
        Ok(Some(n)) if n.kind == Kind::Map => s(&n, "base"),
        _ => String::new(),
    }
}

/// 台本の中身を読み、形を確かめる。
pub fn parse_explain(text: &str, bundle: &str, fingerprint: &str, targets: &BTreeSet<String>) -> Result<Explain, Vec<String>> {
    let root = match yaml::parse(text) {
        Ok(Some(n)) if n.kind == Kind::Map => n,
        Ok(_) => return Err(vec!["台本が YAML の対応表（キーと値）になっていません".into()]),
        Err(e) => return Err(vec![format!("台本の YAML を読めません: {e}")]),
    };
    let mut errs = vec![];
    if s(&root, "format") != FORMAT {
        errs.push(format!("format は {FORMAT} です"));
    }
    let b = s(&root, "bundle");
    if b != bundle {
        errs.push(format!("台本の工程成果物（{b}）が、表示する工程成果物（{bundle}）と違います"));
    }
    let fp = s(&root, "fingerprint");
    if fp.is_empty() {
        errs.push(format!("fingerprint がありません（今の本文の指紋は {fingerprint}。sdh explain --targets で出せる）"));
    } else if fp != fingerprint {
        errs.push(format!("台本が古い：台本を書いた後に本文（YAML）が変わりました（台本の指紋 {fp}、今の本文 {fingerprint}）。台本を書き直し、fingerprint を {fingerprint} にしてください"));
    }
    let mut voices = BTreeMap::new();
    if let Some(vs) = root.get("voices").filter(|v| v.kind == Kind::Map) {
        for (k, v) in vs.pairs() {
            let speed_s = s(v, "speed");
            let speed = if speed_s.is_empty() { DEFAULT_SPEED } else { speed_s.parse::<f64>().unwrap_or(0.0) };
            let voice = Voice { name: s(v, "name"), credit: s(v, "credit"), speaker: s(v, "speaker"), speed, image: s(v, "image") };
            if voice.image.starts_with("sdh:") && mascot(&voice.image).is_none() {
                let names: Vec<&str> = MASCOTS.iter().map(|(n, _)| *n).collect();
                errs.push(format!("voices の {} の image {} は、組み込みの立ち絵にありません（sdh:{}）（line {}）", k.value, voice.image, names.join("・sdh:"), k.line));
            } else if voice.image.starts_with('/') || voice.image.split(['/', '\\']).any(|p| p == "..") {
                errs.push(format!("voices の {} の image は、リポジトリの根からの相対パスにします（line {}）", k.value, k.line));
            }
            if voice.name.is_empty() {
                errs.push(format!("voices の {} に name がありません（line {}）", k.value, k.line));
            }
            if !voice.speaker.is_empty() && voice.credit.is_empty() {
                errs.push(format!("voices の {} は音声で話すので、credit（音声の利用規約が求める表記）が要ります（line {}）", k.value, k.line));
            }
            if !(0.5..=2.0).contains(&speed) {
                errs.push(format!("voices の {} の speed は 0.5〜2.0 の数です（line {}）", k.value, k.line));
            }
            voices.insert(k.value.clone(), voice);
        }
    }
    if voices.is_empty() {
        errs.push("voices がありません".into());
    }
    let mut steps = vec![];
    match root.get("steps").filter(|v| v.kind == Kind::Seq) {
        None => errs.push("steps がありません".into()),
        Some(seq) => {
            for (i, n) in seq.content.iter().enumerate() {
                let at = format!("steps の {} 番目（line {}）", i + 1, n.line);
                let text = s(n, "text");
                let say = s(n, "say");
                let say = if say.is_empty() { text.clone() } else { say };
                let mut st = Step { target: s(n, "target"), who: s(n, "who"), text, say, mood: s(n, "mood"), audio: String::new() };
                if !crate::voice::valid_mood(&st.mood) {
                    errs.push(format!("{at}：mood は {} のどれかです（省くと normal）", crate::voice::MOODS.iter().map(|(m, _)| *m).collect::<Vec<_>>().join("・")));
                }
                if !targets.contains(&st.target) {
                    errs.push(format!("{at}：target {} は本文にありません（sdh explain --targets で確かめる）", st.target));
                }
                match voices.get(&st.who) {
                    None => errs.push(format!("{at}：who {} が voices にありません", st.who)),
                    Some(v) if !v.speaker.is_empty() => st.audio = audio_name(&v.speaker, v.speed, &st.mood, &st.say),
                    Some(_) => {}
                }
                let len = st.text.chars().count();
                if len == 0 || len > MAX_TEXT {
                    errs.push(format!("{at}：text は 1〜{MAX_TEXT} 字です（{len} 字）"));
                }
                // 字幕は目で読むもの。数は本文と同じ算用数字で書き、読み方は say に書く
                if let Some(m) = kanji_number(&st.text) {
                    errs.push(format!("{at}：字幕（text）の数は算用数字で書きます（「{m}」）。読み方を変えたいときは say に書きます"));
                }
                // 実装と検証：合否・受領証の話は、本文の検証の結果か受入基準の行を指す（画面に無いものを、あるように言わない）
                if bundle.split(':').next() == Some("verify") && VERIFY_WORDS.iter().any(|w| st.text.contains(w)) && !VERIFY_TARGETS.iter().any(|p| st.target.starts_with(p)) {
                    errs.push(format!(
                        "{at}：合否・受領証の話は、検証の結果（verify-receipt・verify-notpass・verify-review）か、要約の機能仕様の行（sum-…）か、決めることの項目（q-…）を指します（target {}）",
                        st.target
                    ));
                }
                steps.push(st);
            }
        }
    }
    if steps.is_empty() && errs.is_empty() {
        errs.push("steps が空です".into());
    }
    if errs.is_empty() { Ok(Explain { bundle: b, base: s(&root, "base"), voices, steps }) } else { Err(errs) }
}

/// 字幕の数（2 桁以上の数と、小数・版）が、セリフの指す場所の本文にあるかを確かめる。
/// 本文に無い数（記録に残らない数や、別の場所の数）を、画面にあるように言わないため。texts は id → 本文の文字。
pub fn number_problems(e: &Explain, texts: &BTreeMap<String, String>) -> Vec<String> {
    let re = regex::Regex::new(r"[0-9][0-9,]*(?:\.[0-9]+)*").expect("正規表現");
    let mut out = vec![];
    for (i, st) in e.steps.iter().enumerate() {
        let body = texts.get(&st.target).map(|t| t.replace(',', "")).unwrap_or_default();
        for m in re.find_iter(&st.text) {
            let n = m.as_str().trim_end_matches(',').replace(',', "");
            if n.len() < 2 && !n.contains('.') {
                continue;
            }
            if !body.contains(&n) {
                out.push(format!("steps の {} 番目：字幕の数「{}」は、指している場所（{}）の本文にありません。数は、それが出ている場所を指して言います", i + 1, m.as_str(), st.target));
            }
        }
    }
    out
}

/// 台本を読み上げるおよその秒数（字幕の長さから見積もる。再生の仕組みと同じ見積もり）。
pub fn estimate_seconds(e: &Explain) -> f64 {
    e.steps.iter().map(|st| (st.text.chars().count() as f64 * 0.13).max(2.5) + 0.35).sum()
}

/// 実装と検証の台本で、検証の結果を指して言う語。
const VERIFY_WORDS: &[&str] = &["合格", "不合格", "合否", "受領証"];
/// 検証の結果を出している本文の場所。
const VERIFY_TARGETS: &[&str] = &["verify-", "sheet-point", "q-"];

/// 漢数字で書いた数（十・百・千を含み、前後に数字の漢字が付くもの。例「四百二十四」「十三」「一・二十七」）。
/// 「十分」「百聞」のように、数字の漢字が隣に無いものは数として扱わない。
fn kanji_number(t: &str) -> Option<String> {
    let re = regex::Regex::new(r"[〇一二三四五六七八九十百千・]*(?:[一二三四五六七八九][十百千]|[十百千][〇一二三四五六七八九])[〇一二三四五六七八九十百千]*").expect("正規表現");
    // 数でない言葉（「八百屋」など）は除く
    const WORDS: &[&str] = &["八百屋", "八百長", "三百代言", "十八番", "八百万", "四十八手"];
    re.find_iter(t).find(|m| !WORDS.iter().any(|w| t[m.start()..].starts_with(w) || w.contains(m.as_str()) && t.contains(w))).map(|m| m.as_str().trim_matches('・').to_string())
}

#[cfg(test)]
pub(crate) fn kanji_number_for_test(t: &str) -> Option<String> {
    kanji_number(t)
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

/// 音声を作る一覧（同じ音声は 1 つにまとめる）。音声の無い手順は出さない。
pub fn voice_jobs(e: &Explain) -> Vec<VoiceJob> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for st in e.steps.iter().filter(|s| !s.audio.is_empty()) {
        if !seen.insert(st.audio.clone()) {
            continue;
        }
        let v = &e.voices[&st.who];
        out.push(VoiceJob { audio: st.audio.clone(), speaker: v.speaker.clone(), speed: v.speed, text: st.text.clone(), say: st.say.clone(), mood: st.mood.clone() });
    }
    out
}

/// sdh に組み込みの立ち絵（sdh のマスコット。`image: sdh:<名前>` で使う）。
pub const MASCOTS: &[(&str, &str)] = &[("miru", include_str!("mascot/miru.svg")), ("toi", include_str!("mascot/toi.svg"))];

/// 組み込みの立ち絵の SVG（`sdh:<名前>` のとき）。
pub fn mascot(image: &str) -> Option<&'static str> {
    let name = image.strip_prefix("sdh:")?;
    MASCOTS.iter().find(|(n, _)| *n == name).map(|(_, svg)| *svg)
}
