//! sdh demo：デモ（お披露目）の台本（demo/*.yaml）から、HTML と CSS だけでできた軽いデモ（demo/*.html）を作る。
//!
//! 台本は AI が書き、HTML は sdh が台本から機械的に作る。動画のファイル（mp4 など）は作らない。
//! git で管理できるよう、1 つの HTML に収め、画面の写しは HTML の断片・端末の出力・画像（demo/ の下）のどれかで書く。
//! 読み上げの音声は、VOICEVOX でスライドごとに作り、MP3 にして demo/audio/<台本の名前>/ に置く。音声はコミットしない
//! （demo/.gitignore で外す。履歴が太るため）。台本と HTML はコミットする。音声の無い手元では、sdh demo で作り直す。
//! 声の既定は四国めたん（クレジット「VOICEVOX:四国めたん」を、ページに常に出す）。音声が無いスライドは、字幕だけで進む。
//! スライドごとに気分（mood）を書くと、声のスタイル（あまあま・ツンツンなど）と抑揚・高さ・速さを変えて読む（voice::MOODS）。
//! 製品のデモは、章（chapters）でストーリーごとに区切り、章の始めに、そのストーリーの困りごとを話すスライドを自動で挟む。
//! 製品のデモのスライドは、ストーリーのデモのスライドを from で指して使える（写さないので、片方だけ直して食い違うことがない）。
//!
//! 台本は 3 種類で、製品 → ストーリー → 変更点の木になる：
//!   - product：製品のデモ。今の製品の全体を、ストーリーを章にして説明する（demo/product.yaml。作業のたびに書き直す）。
//!     旧名の full（demo/full.yaml）も、製品のデモとして読む。
//!   - story：ストーリーのデモ。頼んだものが出来たかを説明する（demo/story-<STORY>.yaml。作業のたびに今の製品に合わせて書き直す）。
//!     初めて書き直すとき、sdh demo が前の版（HEAD のもの）を初期版（demo/story-<STORY>-initial.yaml。edition: initial）として残す。
//!     初期版は書き直さない。2 回目以降の版は残さない（過去の版は git の履歴で見る）。
//!   - change：変更要求で変わったところだけを説明する（demo/change-<CHG>.yaml。承認した後は書き直さない）。
//!     木では、変更要求が影響するすべてのストーリーの下に並ぶ（change_stories）。

use std::path::Path;

use super::flags::Flags;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, Io, report_err, root_of};
use crate::spec::{self, Spec};
use crate::util::{glob, join, sha256_hex};

pub const DEMO_FORMAT: &str = "sdh/demo@1";
pub const DEMO_DIR: &str = "demo";
/// 製品のデモの旧名（demo/full.yaml）。製品のデモとして読む
pub const KIND_FULL: &str = "full";
pub const KIND_PRODUCT: &str = "product";
pub const KIND_STORY: &str = "story";
pub const KIND_CHANGE: &str = "change";
/// ストーリーのデモの初期版の印（edition: initial）
pub const EDITION_INITIAL: &str = "initial";
/// 初期版が使う画像の置き場（demo/ からの相対。この下に <STORY>/ を作る）
pub const INITIAL_ASSETS: &str = "assets/initial";
pub const AUDIO_DIR: &str = "audio";

/// デモで使ってよい声（音声の利用規約を確かめたもの。NOTICE.md）。クレジットで指す。
pub const CONFIRMED_CREDITS: &[&str] = &["VOICEVOX:冥鳴ひまり", "VOICEVOX:ずんだもん", "VOICEVOX:四国めたん"];
/// 声の既定：四国めたん（ノーマル。気分でスタイルを変える）。
pub const DEFAULT_SPEAKER: &str = "2";
pub const DEFAULT_CREDIT: &str = "VOICEVOX:四国めたん";
/// 表紙の気分の既定（明るく始める）。
pub const COVER_MOOD: &str = "bright";

/// 読み上げる声。省くと四国めたん。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DemoVoice {
    /// VOICEVOX の話者（スタイル）の番号
    pub speaker: String,
    /// 音声の利用規約が求めるクレジット（例：VOICEVOX:冥鳴ひまり）
    pub credit: String,
    /// 話す速さ（省くと 1.0）
    pub speed: f64,
}
crate::yaml_struct!(DemoVoice { speaker: String = "speaker", credit: String = "credit", speed: f64 = "speed" });

/// 製品のデモの章 1 つ（ストーリー 1 つ）。章の始めに、この内容のスライドを自動で挟む。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chapter {
    /// 章のストーリー
    pub story: String,
    /// 章の題（見る人の言葉で。例：設定ファイルを、どの PC でも同じに）
    pub title: String,
    /// 章の始めに話すこと（誰が、何に困っていたか。1〜2 文）
    pub narration: String,
    pub say: String,
    /// 気分（省くと worried。困りごとを話すため）
    pub mood: String,
}
crate::yaml_struct!(Chapter { story: String = "story", title: String = "title", narration: String = "narration", say: String = "say", mood: String = "mood" });

/// ストーリーのデモのスライドを指す（製品のデモで使う）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneRef {
    pub story: String,
    /// スライドの番号（1 から）
    pub scene: i64,
}
crate::yaml_struct!(SceneRef { story: String = "story", scene: i64 = "scene" });

/// 章の始めのスライドに付ける気分の既定。
pub const CHAPTER_MOOD: &str = "worried";

/// ページ 1 枚（表紙・章の始め・スライド）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    Cover,
    /// chapters の何番目か
    Chapter(usize),
    /// scenes の何番目か
    Scene(usize),
}

/// デモの台本。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Demo {
    pub format: String,
    /// product（製品）/ story（ストーリー）/ change（変更点）。旧名の full は product と同じ
    pub kind: String,
    /// 変更要求の ID（change のとき）
    pub change: String,
    /// ストーリー（story のときは必須。change では、もとになったストーリー。任意）
    pub story: String,
    /// story のときだけ：initial なら初期版（sdh demo が残す写し。書き直さない）
    pub edition: String,
    pub title: String,
    /// 最初の画面に出す 1〜2 文（何を作ったか）
    pub summary: String,
    /// 表紙の気分（省くと bright）
    pub mood: String,
    pub voice: Option<DemoVoice>,
    /// 製品のデモの章（ストーリーごと）
    pub chapters: Vec<Chapter>,
    pub scenes: Vec<Scene>,
}

/// スライド 1 つ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub title: String,
    /// このスライドが説明するストーリー（製品のデモでは章になる。変更点のデモでは、どのストーリーの話か。任意）
    pub story: String,
    /// 字幕（読み上げる文）
    pub narration: String,
    /// 読み（字幕と読みが違うときだけ。英字・記号の読みなど）
    pub say: String,
    /// スライドの長さ（秒）。省くと、字幕の長さから決める
    pub seconds: i64,
    /// 箇条で出す要点（任意）
    pub points: Vec<String>,
    /// 変更の解説で、前と後を並べるときの「前」の画面（任意）
    pub before: Option<Screen>,
    pub screen: Option<Screen>,
    /// 気分（読み上げの感情。voice::MOODS。省くと normal）
    pub mood: String,
    /// 製品のデモで、ストーリーのデモのスライドをそのまま使うとき（ほかの欄は書かない）
    pub from: Option<SceneRef>,
}

/// 画面の写し。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    /// html（画面を写した HTML の断片）/ terminal（端末の入力と出力）/ image（demo/ の下の画像）
    pub kind: String,
    pub body: String,
    pub src: String,
    pub caption: String,
}

crate::yaml_struct!(Screen { kind: String = "kind", body: String = "body", src: String = "src", caption: String = "caption" });
crate::yaml_struct!(Scene {
    title: String = "title",
    story: String = "story",
    narration: String = "narration",
    say: String = "say",
    seconds: i64 = "seconds",
    points: Vec<String> = "points",
    before: Option<Screen> = "before",
    screen: Option<Screen> = "screen",
    mood: String = "mood",
    from: Option<SceneRef> = "from",
});
crate::yaml_struct!(Demo {
    format: String = "format",
    kind: String = "kind",
    change: String = "change",
    story: String = "story",
    edition: String = "edition",
    title: String = "title",
    summary: String = "summary",
    mood: String = "mood",
    voice: Option<DemoVoice> = "voice",
    chapters: Vec<Chapter> = "chapters",
    scenes: Vec<Scene> = "scenes",
});

impl Demo {
    /// 製品のデモか（旧名の full を含む）。
    pub fn is_product(&self) -> bool {
        self.kind == KIND_PRODUCT || self.kind == KIND_FULL
    }

    /// ストーリーのデモの初期版か。
    pub fn is_initial(&self) -> bool {
        self.kind == KIND_STORY && self.edition == EDITION_INITIAL
    }

    /// 見出しに出す種類。
    pub fn kind_label(&self) -> String {
        kind_label(&self.kind, &self.edition, &self.change)
    }

    /// 使う声（書いていなければ四国めたん）。
    pub fn voice(&self) -> DemoVoice {
        let mut v = self.voice.clone().unwrap_or_default();
        if v.speaker.is_empty() && v.credit.is_empty() {
            v.speaker = DEFAULT_SPEAKER.into();
            v.credit = DEFAULT_CREDIT.into();
        }
        if v.speed <= 0.0 {
            v.speed = 1.0;
        }
        v
    }

    /// ページの順。製品のデモでは、ストーリーが替わるスライドの前に、その章の始めを挟む。
    pub fn pages(&self) -> Vec<Page> {
        let mut out = vec![Page::Cover];
        let mut prev = "";
        for (i, sc) in self.scenes.iter().enumerate() {
            if self.is_product() && !sc.story.is_empty() && sc.story != prev
                && let Some(c) = self.chapters.iter().position(|c| c.story == sc.story)
            {
                out.push(Page::Chapter(c));
            }
            prev = sc.story.as_str();
            out.push(Page::Scene(i));
        }
        out
    }

    /// 通しで流したときの、およその長さ（秒）。
    pub fn seconds(&self) -> i64 {
        let ms: i64 = self
            .pages()
            .into_iter()
            .map(|p| match p {
                Page::Cover => 5000,
                Page::Chapter(c) => chapter_ms(&self.chapters[c]),
                Page::Scene(i) => duration_ms(&self.scenes[i]),
            })
            .sum();
        (ms + 999) / 1000
    }

    /// ページの順に、読み上げる文と気分。
    pub fn lines(&self) -> Vec<(String, String)> {
        let pick = |say: &str, text: &str| if say.trim().is_empty() { text.to_string() } else { say.to_string() };
        let or = |m: &str, d: &str| if m.is_empty() { d.to_string() } else { m.to_string() };
        self.pages()
            .into_iter()
            .map(|p| match p {
                Page::Cover => (format!("{}。{}", self.title.trim_end_matches('。'), self.summary), or(&self.mood, COVER_MOOD)),
                Page::Chapter(c) => {
                    let c = &self.chapters[c];
                    (format!("{}。{}", c.title.trim_end_matches('。'), pick(&c.say, &c.narration)), or(&c.mood, CHAPTER_MOOD))
                }
                Page::Scene(i) => {
                    let sc = &self.scenes[i];
                    (pick(&sc.say, &sc.narration), or(&sc.mood, "normal"))
                }
            })
            .collect()
    }
}

/// demo/ に、音声（audio/）を git から外す .gitignore を置く（すでにあれば触らない）。
fn ignore_audio(dir: &Path) {
    let p = dir.join(".gitignore");
    if !p.exists() {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(p, "# sdh が置く。台本（*.yaml）と HTML はコミットし、手元で作る音声は外す\naudio/\n");
    }
}

/// 台本の音声の置き場所（demo/audio/<台本の名前>）。
pub fn audio_dir(script: &str) -> String {
    let stem = crate::util::base(script).trim_end_matches(".yaml").to_string();
    format!("{DEMO_DIR}/{AUDIO_DIR}/{stem}")
}

/// 1 つの文の音声のファイル名。声と速さと気分と文（と抑揚の決め方の版）から決める（同じなら作り直さない）。
pub fn audio_name(v: &DemoVoice, mood: &str, text: &str) -> String {
    format!("{}.mp3", &sha256_hex(format!("{}\n{}\n{}\n{mood}\n{text}", v.speaker, v.speed, crate::voice::TONE_VERSION).as_bytes())[..16])
}

/// 台本の文ごとの音声の、HTML からの相対の場所（demo/ から見た場所）。
fn audio_refs(script: &str, d: &Demo) -> Vec<String> {
    let v = d.voice();
    let dir = audio_dir(script);
    let rel = dir.strip_prefix(&format!("{DEMO_DIR}/")).unwrap_or(&dir).to_string();
    d.lines().iter().map(|(t, m)| format!("{rel}/{}", audio_name(&v, m, t))).collect()
}

/// まだ無い音声（根からの相対の場所）。
fn missing_audio(root: &Path, script: &str, d: &Demo) -> Vec<String> {
    audio_refs(script, d).into_iter().map(|r| format!("{DEMO_DIR}/{r}")).filter(|p| !join(root, p).exists()).collect()
}

/// 台本の置き場所から、HTML の置き場所を求める（demo/full.yaml → demo/full.html）。
pub fn html_path(script: &str) -> String {
    format!("{}.html", script.strip_suffix(".yaml").unwrap_or(script))
}

/// 変更要求のデモの台本の置き場所。
pub fn change_script(id: &str) -> String {
    format!("{DEMO_DIR}/change-{id}.yaml")
}

/// 製品のデモの旧名の台本の置き場所。
pub fn full_script() -> String {
    format!("{DEMO_DIR}/{KIND_FULL}.yaml")
}

/// 製品のデモの台本の置き場所。
pub fn product_script() -> String {
    format!("{DEMO_DIR}/{KIND_PRODUCT}.yaml")
}

/// ストーリーのデモの台本の置き場所。
pub fn story_script(id: &str) -> String {
    format!("{DEMO_DIR}/story-{id}.yaml")
}

/// ストーリーのデモの初期版の台本の置き場所。
pub fn initial_script(id: &str) -> String {
    format!("{DEMO_DIR}/story-{id}-initial.yaml")
}

/// 今ある製品のデモの台本（product が無ければ旧名の full）。
pub fn existing_product_script(root: &Path) -> Option<String> {
    [product_script(), full_script()].into_iter().find(|p| join(root, p).exists())
}

/// 見出しに出す種類（台本の kind・edition・change から）。
pub fn kind_label(kind: &str, edition: &str, change: &str) -> String {
    match kind {
        KIND_CHANGE => format!("変更点のデモ（{change}）"),
        KIND_STORY if edition == EDITION_INITIAL => "ストーリーのデモ（初期版）".to_string(),
        KIND_STORY => "ストーリーのデモ".to_string(),
        _ => "製品のデモ".to_string(),
    }
}

/// 変更要求が影響するストーリー（もとになったストーリーを先に、あとはストーリーの順）。
/// 変更要求の affects から影響範囲（spec の要素）をたどり、そこに入る機能・要求・受入基準の機能が応えるストーリーを集める。
pub fn change_stories(s: &Spec, id: &str) -> Vec<String> {
    let Some(c) = s.changes.iter().find(|c| c.value.id == id) else { return vec![] };
    let mut hit: std::collections::BTreeSet<String> = c.value.affects.iter().cloned().collect();
    if let Ok(im) = crate::impact::compute(s, &[], &[], crate::impact::Origin::Id(id)) {
        hit.extend(im.spec);
    }
    let mut touched: std::collections::BTreeSet<&str> = Default::default();
    for f in &s.features {
        let f = &f.value;
        if hit.contains(&f.id) || f.requirements.iter().any(|r| hit.contains(&r.id)) || f.acceptance.iter().any(|a| hit.contains(&a.id)) {
            touched.extend(f.stories.iter().map(String::as_str));
        }
    }
    let mut out = vec![];
    if !c.value.story.is_empty() {
        out.push(c.value.story.clone());
    }
    for st in &s.stories {
        if touched.contains(st.value.id.as_str()) && !out.contains(&st.value.id) {
            out.push(st.value.id.clone());
        }
    }
    out
}

/// 機能につながっているストーリー（製品のデモが章として触れるべきもの）。
fn stories_with_features(s: &Spec) -> Vec<String> {
    s.stories.iter().map(|x| x.value.id.clone()).filter(|id| s.features.iter().any(|f| f.value.stories.contains(id))).collect()
}

/// 台本の形を確かめる。問題の一覧を返す（無ければ空）。
pub fn validate(s: &Spec, rel: &str, d: &Demo) -> Vec<String> {
    let mut out = vec![];
    if d.format != DEMO_FORMAT {
        out.push(format!("format は {DEMO_FORMAT} です"));
    }
    let known_story = |id: &str| s.stories.iter().any(|x| x.value.id == id);
    if !d.edition.is_empty() && !(d.kind == KIND_STORY && d.edition == EDITION_INITIAL) {
        out.push(format!("edition は、ストーリーのデモ（kind: story）の初期版にだけ {EDITION_INITIAL} と書きます"));
    }
    let moods = || crate::voice::MOODS.iter().map(|(m, _)| *m).collect::<Vec<_>>().join("・");
    if !crate::voice::valid_mood(&d.mood) {
        out.push(format!("表紙の mood は {} のどれかです", moods()));
    }
    if !d.chapters.is_empty() && !d.is_product() {
        out.push("chapters（章）は、製品のデモにだけ書きます".into());
    }
    if d.is_product() {
        let mut seen: Vec<&str> = vec![];
        for (i, c) in d.chapters.iter().enumerate() {
            let at = format!("章 {}", i + 1);
            if !known_story(&c.story) {
                out.push(format!("{at}：ストーリー {} はありません", c.story));
            }
            if c.title.trim().is_empty() || c.narration.trim().is_empty() {
                out.push(format!("{at}：title（章の題）と narration（誰が、何に困っていたか）が要ります"));
            }
            if !crate::voice::valid_mood(&c.mood) {
                out.push(format!("{at}：mood は {} のどれかです", moods()));
            }
            if !d.scenes.iter().any(|x| x.story == c.story) {
                out.push(format!("{at}：ストーリー {} のスライドがありません（スライドの story に書く）", c.story));
            }
        }
        let mut prev = "";
        for (i, sc) in d.scenes.iter().enumerate() {
            if sc.story.is_empty() || sc.story == prev {
                prev = sc.story.as_str();
                continue;
            }
            if seen.contains(&sc.story.as_str()) {
                out.push(format!("スライド {}：ストーリー {} のスライドは、章ごとにまとめて並べます（離れた所にもあります）", i + 1, sc.story));
            }
            if !d.chapters.iter().any(|c| c.story == sc.story) {
                out.push(format!("スライド {}：ストーリー {} の章（chapters）がありません（章の題と、誰が何に困っていたかを書く）", i + 1, sc.story));
            }
            seen.push(sc.story.as_str());
            prev = sc.story.as_str();
        }
    }
    match d.kind.as_str() {
        KIND_PRODUCT => {
            if rel != product_script() {
                out.push(format!("製品のデモ（kind: product）の台本は {} に置きます", product_script()));
            }
        }
        KIND_FULL => {
            if rel != full_script() {
                out.push(format!("製品のデモの旧名（kind: full）の台本は {} に置きます（新しく書くなら kind: product で {}）", full_script(), product_script()));
            }
        }
        KIND_STORY => {
            if d.story.is_empty() {
                out.push("ストーリーのデモ（kind: story）には story（ストーリーの ID）が要ります".into());
            } else {
                let want = if d.is_initial() { initial_script(&d.story) } else { story_script(&d.story) };
                if rel != want {
                    out.push(format!("{}の台本は {want} に置きます", d.kind_label()));
                }
            }
        }
        KIND_CHANGE => {
            if d.change.is_empty() {
                out.push("変更のデモ（kind: change）には change（変更要求の ID）が要ります".into());
            } else {
                if !s.changes.iter().any(|c| c.value.id == d.change) {
                    out.push(format!("変更要求 {} はありません", d.change));
                }
                if rel != change_script(&d.change) {
                    out.push(format!("変更のデモの台本は {} に置きます", change_script(&d.change)));
                }
            }
        }
        _ => out.push("kind は product（製品）・story（ストーリー）・change（変更点だけ）のどれかです".into()),
    }
    if !d.story.is_empty() && !known_story(&d.story) {
        out.push(format!("ストーリー {} はありません", d.story));
    }
    if d.title.trim().is_empty() {
        out.push("title（デモの題）が要ります".into());
    }
    if d.scenes.is_empty() {
        out.push("scenes（スライド）が 1 つも無い".into());
    }
    let v = d.voice();
    if v.speaker.is_empty() || !v.speaker.chars().all(|c| c.is_ascii_digit()) {
        out.push("voice の speaker（VOICEVOX の話者の番号）は数で書きます".into());
    }
    if !CONFIRMED_CREDITS.contains(&v.credit.as_str()) {
        out.push(format!("voice の credit は、利用規約を確かめた声のどれかです（{}。NOTICE.md）", CONFIRMED_CREDITS.join("・")));
    }
    let dir = Path::new(rel).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    for (i, sc) in d.scenes.iter().enumerate() {
        let at = format!("スライド {}", i + 1);
        if sc.title.trim().is_empty() {
            out.push(format!("{at}：title が要ります"));
        }
        if !sc.story.is_empty() && !known_story(&sc.story) {
            out.push(format!("{at}：ストーリー {} はありません", sc.story));
        }
        if !crate::voice::valid_mood(&sc.mood) {
            out.push(format!("{at}：mood は {} のどれかです", moods()));
        }
        if sc.narration.trim().is_empty() {
            out.push(format!("{at}：narration（字幕）が要ります"));
        }
        if sc.seconds < 0 {
            out.push(format!("{at}：seconds は 0 以上です"));
        }
        for (name, scr) in [("screen", &sc.screen), ("before", &sc.before)] {
            let Some(scr) = scr else { continue };
            match scr.kind.as_str() {
                "html" | "terminal" => {
                    if scr.body.trim().is_empty() {
                        out.push(format!("{at}：{name} の body が空です"));
                    }
                    if scr.kind == "html" && scr.body.to_lowercase().contains("<script") {
                        out.push(format!("{at}：{name} の HTML に script を書きません（画面の写しは見た目だけ）"));
                    }
                }
                "image" => {
                    if scr.src.is_empty() || scr.src.contains("://") || scr.src.starts_with('/') || scr.src.contains("..") {
                        out.push(format!("{at}：{name} の src は、台本と同じフォルダーからの相対の場所で書きます（例：assets/top.png）"));
                    } else if !join(&s.root, &format!("{dir}/{}", scr.src)).exists() {
                        out.push(format!("{at}：{name} の画像 {dir}/{} がありません", scr.src));
                    }
                }
                _ => out.push(format!("{at}：{name} の kind は html・terminal・image のどれかです")),
            }
        }
    }
    out
}

/// 読み込んだ台本。from で指したスライドは、指した先の中身に置き換えてある。
pub struct Loaded {
    pub demo: Demo,
    /// 台本そのものの中身
    pub raw: Vec<u8>,
    /// HTML に埋め込む指紋（台本と、from で指したストーリーのデモの台本から作る。指した先が変わっても古くなる）
    pub digest: String,
}

/// 台本を読み、from で指したスライドを、ストーリーのデモ（最新）のスライドに置き換える。
pub fn load_demo(root: &Path, rel: &str) -> Result<Loaded, String> {
    let raw = std::fs::read(join(root, rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    let mut demo: Demo = crate::yaml::from_str(&String::from_utf8_lossy(&raw)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    let mut used: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
    let mut errs = vec![];
    for (i, sc) in demo.scenes.iter_mut().enumerate() {
        let Some(r) = sc.from.clone() else { continue };
        let at = format!("スライド {}", i + 1);
        if !demo.kind.is_empty() && demo.kind != KIND_PRODUCT && demo.kind != KIND_FULL {
            errs.push(format!("{at}：from は製品のデモにだけ書きます"));
            continue;
        }
        let filled = !sc.title.is_empty() || !sc.narration.is_empty() || !sc.say.is_empty() || !sc.points.is_empty() || sc.screen.is_some() || sc.before.is_some() || sc.seconds != 0;
        if filled {
            errs.push(format!("{at}：from と一緒に、title・narration・screen などは書きません（指したスライドをそのまま使う。気分だけは mood で変えられる）"));
            continue;
        }
        let src = story_script(&r.story);
        if !used.contains_key(&src) {
            match std::fs::read(join(root, &src)) {
                Ok(b) => {
                    used.insert(src.clone(), b);
                }
                Err(_) => {
                    errs.push(format!("{at}：from のストーリーのデモ {src} がありません"));
                    continue;
                }
            }
        }
        let other: Demo = match crate::yaml::from_str(&String::from_utf8_lossy(&used[&src])) {
            Ok(d) => d,
            Err(e) => {
                errs.push(format!("{at}：{src} を読めません: {e}"));
                continue;
            }
        };
        let Some(t) = usize::try_from(r.scene).ok().filter(|n| *n >= 1).and_then(|n| other.scenes.get(n - 1)) else {
            errs.push(format!("{at}：{src} にスライド {} はありません（スライドは 1〜{}）", r.scene, other.scenes.len()));
            continue;
        };
        let mood = if sc.mood.is_empty() { t.mood.clone() } else { sc.mood.clone() };
        let story = if sc.story.is_empty() { r.story.clone() } else { sc.story.clone() };
        *sc = Scene { story, mood, from: Some(r), ..t.clone() };
    }
    if !errs.is_empty() {
        return Err(format!("{rel}：{}", errs.join("／")));
    }
    let mut all = raw.clone();
    for (k, b) in &used {
        all.extend_from_slice(format!("\n--- {k}\n").as_bytes());
        all.extend_from_slice(b);
    }
    Ok(Loaded { demo, digest: digest(&all), raw })
}

/// 台本の指紋（HTML に埋め込み、台本と HTML が合っているかを確かめる）。
fn digest(b: &[u8]) -> String {
    sha256_hex(b)[..16].to_string()
}

/// HTML に埋め込まれた台本の指紋。
fn embedded_digest(html: &str) -> Option<String> {
    let k = "<meta name=\"sdh-demo-digest\" content=\"";
    let i = html.find(k)? + k.len();
    let rest = &html[i..];
    Some(rest[..rest.find('"')?].to_string())
}

/// デモの状態（sdh status で使う）：台本ごとに、問題があれば 1 行。
pub fn demo_problems(s: &Spec) -> Vec<String> {
    let mut out = vec![];
    for rel in glob(&s.root, &format!("{DEMO_DIR}/*.yaml")) {
        match load_demo(&s.root, &rel) {
            Err(e) => out.push(e),
            Ok(Loaded { demo: d, raw: b, digest: dg }) => {
                let ps = validate(s, &rel, &d);
                if !ps.is_empty() {
                    out.push(format!("{rel}：{}", ps.join("／")));
                    continue;
                }
                if d.kind == KIND_FULL {
                    out.push(format!("{rel}：製品のデモの旧名です。kind: product にして {} へ移します（ストーリーごとのデモは {}）", product_script(), story_script("<STORY>")));
                }
                if d.is_product() {
                    let covered: Vec<&str> = d.scenes.iter().map(|x| x.story.as_str()).chain(std::iter::once(d.story.as_str())).collect();
                    let lack: Vec<String> = stories_with_features(s).into_iter().filter(|id| !covered.contains(&id.as_str())).collect();
                    if !lack.is_empty() {
                        out.push(format!("{rel}：製品のデモに、ストーリー {} のスライドがありません（スライドの story にストーリーを書き、章にする）", lack.join("・")));
                    }
                }
                if d.is_initial() && head_bytes(&s.root, &rel).is_some_and(|h| h != b) {
                    out.push(format!("{rel}：初期版は書き直しません（git checkout HEAD -- {rel} で戻す）"));
                }
                let html = html_path(&rel);
                match std::fs::read_to_string(join(&s.root, &html)) {
                    Err(_) => out.push(format!("{html} がありません（sdh demo {rel} で作る）")),
                    Ok(h) if embedded_digest(&h).as_deref() != Some(dg.as_str()) => out.push(format!("{html} が台本より古い（sdh demo {rel} で作り直す）")),
                    Ok(_) => {
                        let m = missing_audio(&s.root, &rel, &d);
                        if !m.is_empty() {
                            out.push(format!("{rel} の音声が {} 件ありません（sdh demo {rel} で VOICEVOX から作る）", m.len()));
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn cmd_demo(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("demo");
    let url_default = std::env::var("VOICEVOX_URL").ok().filter(|v| !v.is_empty()).unwrap_or_default();
    fs.string("root", ".", "リポジトリの根")
        .bool("check", "台本の形と、HTML が台本と合っているか、音声がそろっているかだけを確かめる（何も書かない）")
        .bool("no-voice", "音声を作らない（音声の無いスライドは字幕だけで進む。--check では音声を確かめない）")
        .string("url", &url_default, "VOICEVOX ENGINE の URL（環境変数 VOICEVOX_URL でも指定できる）。既定は sdh explain と同じに探し、無ければ起動する")
        .string("runtime", "", "VOICEVOX を起動するコンテナの実行環境（docker・podman・nerdctl）")
        .int("wait", 180, "VOICEVOX の起動を待つ秒数");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let mut targets: Vec<String> = fs.args().iter().map(|a| a.trim_start_matches("./").replace('\\', "/")).collect();
    if targets.is_empty() {
        targets = glob(&root, &format!("{DEMO_DIR}/*.yaml"));
    }
    if targets.is_empty() {
        let _ = writeln!(io.stdout, "デモの台本はまだありません（{}・{}・{}）", product_script(), story_script("<STORY>"), change_script("<CHG>"));
        return EXIT_OK;
    }
    let mut failed = false;
    let no_voice = fs.flag("no-voice");
    // VOICEVOX は、作る音声があるときに 1 回だけ探す（起動したら、最後に止める）
    let mut vv: Option<Result<crate::voice::Ready, String>> = None;
    let mut i = 0;
    while i < targets.len() {
        let rel = &targets[i].clone();
        i += 1;
        let Loaded { demo: d, raw: b, digest: dg } = match load_demo(&root, rel) {
            Ok(x) => x,
            Err(e) => {
                let _ = writeln!(io.stdout, "[エラー] {e}");
                failed = true;
                continue;
            }
        };
        let ps = validate(&s, rel, &d);
        if !ps.is_empty() {
            for p in ps {
                let _ = writeln!(io.stdout, "[エラー] {rel}：{p}");
            }
            failed = true;
            continue;
        }
        // ストーリーのデモを初めて書き直したとき：前の版（HEAD のもの）を初期版として残し、続けて初期版の HTML も作る
        if !fs.flag("check") && d.kind == KIND_STORY && !d.is_initial() {
            match snapshot_initial(&root, rel, &d.story, &b) {
                Ok(Some(init)) => {
                    let _ = writeln!(io.stdout, "初期版を残しました：{init}（{rel} の前の版。以後は書き直しません。台本と一緒にコミットしてください）");
                    if !targets.contains(&init) {
                        targets.push(init);
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    let _ = writeln!(io.stdout, "[エラー] 初期版を残せません：{e}");
                    failed = true;
                }
            }
        }
        // 無理に和語にした言い方（警告。HTML は作る。初期版は書き直さないので見ない）
        if !d.is_initial()
            && let Ok(dict) = crate::wording::load(&root)
        {
            let ls = crate::wording::lines(rel, &crate::wording::scan(&dict, &String::from_utf8_lossy(&b)));
            for l in ls.iter().take(20) {
                let _ = writeln!(io.stdout, "[言い換え] {l}");
            }
            if ls.len() > 20 {
                let _ = writeln!(io.stdout, "[言い換え] ほか {} か所（sdh wording {rel} で全部見る）", ls.len() - 20);
            }
        }
        let html = html_path(rel);
        if fs.flag("check") {
            let missing = if no_voice { vec![] } else { missing_audio(&root, rel, &d) };
            match std::fs::read_to_string(join(&root, &html)) {
                Ok(h) if embedded_digest(&h).as_deref() == Some(dg.as_str()) && missing.is_empty() => {
                    let _ = writeln!(io.stdout, "{rel}：問題ありません（{html}）");
                }
                Ok(h) if embedded_digest(&h).as_deref() == Some(dg.as_str()) => {
                    let _ = writeln!(io.stdout, "[音声が無い] {rel} の音声が {} 件ありません（sdh demo {rel} で作る）", missing.len());
                    failed = true;
                }
                Ok(_) => {
                    let _ = writeln!(io.stdout, "[古い] {html} が台本と合っていません（sdh demo {rel} で作り直す）");
                    failed = true;
                }
                Err(_) => {
                    let _ = writeln!(io.stdout, "[無い] {html} がありません（sdh demo {rel} で作る）");
                    failed = true;
                }
            }
            continue;
        }
        // 音声：まだ無いものを VOICEVOX で作り、MP3 にする。台本から消えた文の音声は消す
        if !no_voice {
            ignore_audio(&join(&root, DEMO_DIR));
            let dir = audio_dir(rel);
            let want: std::collections::BTreeSet<String> = audio_refs(rel, &d).into_iter().map(|r| format!("{DEMO_DIR}/{r}")).collect();
            let missing = missing_audio(&root, rel, &d);
            if !missing.is_empty() {
                let ready = vv.get_or_insert_with(|| {
                    let auto = fs.str("url").is_empty();
                    let u = crate::voice::Url::parse(if auto { crate::voice::DEFAULT_URL.to_string() } else { fs.str("url") }.as_str())?;
                    crate::voice::ensure(&u, auto, &fs.str("runtime"), std::time::Duration::from_secs(fs.int_value("wait").max(0) as u64), io.stderr)
                });
                match ready {
                    Ok(r) => {
                        let v = d.voice();
                        let lines = d.lines();
                        let refs = audio_refs(rel, &d);
                        let mut made = 0;
                        for ((t, m), r2) in lines.iter().zip(refs.iter()) {
                            let p = format!("{DEMO_DIR}/{r2}");
                            if join(&root, &p).exists() {
                                continue;
                            }
                            match make_audio(&r.url, &v, m, t, &join(&root, &p)) {
                                Ok(()) => made += 1,
                                Err(e) => {
                                    let _ = writeln!(io.stdout, "[エラー] {e}");
                                    failed = true;
                                }
                            }
                        }
                        let _ = writeln!(io.stdout, "音声を作りました：{made} 件（{dir}。声：{}）", v.credit);
                    }
                    Err(e) => {
                        let _ = writeln!(io.stdout, "[エラー] 音声を作れません：{e}（音声の無いスライドは字幕だけで進みます）");
                        failed = true;
                    }
                }
            }
            if let Ok(rd) = std::fs::read_dir(join(&root, &dir)) {
                for e in rd.flatten() {
                    let p = format!("{dir}/{}", e.file_name().to_string_lossy());
                    if p.ends_with(".mp3") && !want.contains(&p) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
        let story = s.stories.iter().find(|x| x.value.id == d.story).map(|x| &x.value);
        let audios: Vec<Option<String>> = audio_refs(rel, &d).into_iter().map(|r| join(&root, &format!("{DEMO_DIR}/{r}")).exists().then_some(r)).collect();
        let titles: std::collections::BTreeMap<String, String> = s.stories.iter().map(|x| (x.value.id.clone(), if x.value.title.is_empty() { x.value.want.clone() } else { x.value.title.clone() })).collect();
        let page = render(&d, &dg, story, &audios, &titles);
        if let Err(e) = std::fs::write(join(&root, &html), page) {
            let _ = writeln!(io.stderr, "{html} を書けません: {e}");
            return EXIT_USAGE;
        }
        let _ = writeln!(io.stdout, "作りました：{html}（台本 {rel} と一緒にコミットしてください。音声（{DEMO_DIR}/{AUDIO_DIR}/）はコミットしません。ブラウザーで開けば再生されます）");
    }
    if let Some(Ok(r)) = &vv
        && let Some(rt) = &r.started
    {
        crate::voice::stop(rt);
    }
    if failed { EXIT_FAIL } else { EXIT_OK }
}

/// HEAD にあるファイルの中身（無ければ・git が無ければ None）。
fn head_bytes(root: &Path, rel: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("git").arg("-C").arg(root).args(["show", &format!("HEAD:{rel}")]).output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// ストーリーのデモの初期版を残す。初期版がまだ無く、HEAD の台本が今の台本と違うとき（初めて書き直したとき）だけ、
/// HEAD の台本を初期版にする。初期版が使う画像は、HEAD のもの（無ければ手元のもの）を demo/assets/initial/<STORY>/ へ写し、
/// 台本の src をそちらへ向ける（最新版が同じ名前の画像を上書きしても、初期版の見た目が変わらないように）。
/// 残したら、初期版の台本の場所を返す。
fn snapshot_initial(root: &Path, rel: &str, story: &str, now: &[u8]) -> Result<Option<String>, String> {
    let init = initial_script(story);
    if join(root, &init).exists() {
        return Ok(None);
    }
    let Some(old) = head_bytes(root, rel) else { return Ok(None) };
    if old == now {
        return Ok(None);
    }
    let text = String::from_utf8(old).map_err(|_| format!("HEAD の {rel} が UTF-8 ではありません"))?;
    let d: Demo = crate::yaml::from_str(&text).map_err(|e| format!("HEAD の {rel} を読めません: {e}"))?;
    if d.kind != KIND_STORY || d.story != story {
        return Ok(None);
    }
    let dir = Path::new(rel).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let mut srcs: Vec<String> = d.scenes.iter().flat_map(|sc| [&sc.screen, &sc.before]).flatten().filter(|x| x.kind == "image").map(|x| x.src.clone()).collect();
    srcs.sort();
    srcs.dedup();
    let mut out = text.clone();
    for src in &srcs {
        let to = format!("{INITIAL_ASSETS}/{story}/{}", src.strip_prefix("assets/").unwrap_or(src));
        let from = format!("{dir}/{src}");
        let bytes = head_bytes(root, &from).or_else(|| std::fs::read(join(root, &from)).ok()).ok_or_else(|| format!("初期版の画像 {from} が HEAD にも手元にもありません"))?;
        let p = join(root, &format!("{dir}/{to}"));
        p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, bytes)).map_err(|e| format!("{} に書けません: {e}", p.display()))?;
        out = replace_src(&out, src, &to);
    }
    let out = format!("# sdh demo が残したストーリーのデモの初期版（{rel} の最初の版）。書き直しません\nedition: {EDITION_INITIAL}\n{out}");
    std::fs::write(join(root, &init), out).map_err(|e| format!("{init} を書けません: {e}"))?;
    Ok(Some(init))
}

/// 台本の文字列の中の「src: <from>」（引用符付きも）を、<to> に置き換える。ほかの所は触らない。
fn replace_src(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("src:") {
        let (head, tail) = rest.split_at(i + 4);
        out.push_str(head);
        let ws = tail.len() - tail.trim_start_matches([' ', '\t']).len();
        out.push_str(&tail[..ws]);
        let mut t = &tail[ws..];
        let q = t.chars().next().filter(|c| *c == '"' || *c == '\'');
        if let Some(c) = q {
            out.push(c);
            t = &t[1..];
        }
        let end_ok = |r: &str| match q {
            Some(c) => r.starts_with(c),
            None => r.is_empty() || r.starts_with([',', '}', ' ', '\n', '\r', '\t', ']']),
        };
        if t.starts_with(from) && end_ok(&t[from.len()..]) {
            out.push_str(to);
            t = &t[from.len()..];
        }
        rest = t;
    }
    out.push_str(rest);
    out
}

/// 1 つの文の音声を VOICEVOX で作り、MP3 にして置く（作りかけを残さない）。
fn make_audio(u: &crate::voice::Url, v: &DemoVoice, mood: &str, text: &str, path: &Path) -> Result<(), String> {
    let wav = crate::voice::speak(u, &v.speaker, mood, v.speed, text)?;
    let mp3 = crate::serve::export::wav_to_mp3(&wav).map_err(|e| format!("MP3 にできません：{text}（{e}）"))?;
    let tmp = path.with_extension("mp3.part");
    path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&tmp, &mp3)).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{} に書けません：{e}", path.display())
    })
}

// ---- HTML を作る ----

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// スライドの長さ（ミリ秒）。書いていなければ、字幕の文字数から決める（1 文字 0.16 秒、最短 4 秒）。
fn duration_ms(sc: &Scene) -> i64 {
    if sc.seconds > 0 {
        return sc.seconds * 1000;
    }
    let n = sc.narration.chars().count() as i64;
    (n * 160).max(4000) + 800
}

fn screen_html(scr: &Screen, label: &str) -> String {
    let cap = if scr.caption.is_empty() { String::new() } else { format!("<figcaption>{}</figcaption>", esc(&scr.caption)) };
    let tag = if label.is_empty() { String::new() } else { format!("<span class=\"tag\">{}</span>", esc(label)) };
    let inner = match scr.kind.as_str() {
        "terminal" => {
            let lines: String = scr
                .body
                .lines()
                .enumerate()
                .map(|(i, l)| {
                    let cls = if l.starts_with("$ ") || l.starts_with("> ") { "cmd" } else { "out" };
                    format!("<span class=\"ln {cls}\" style=\"--i:{i}\">{}</span>", if l.is_empty() { "&nbsp;".into() } else { esc(l) })
                })
                .collect();
            format!("<div class=\"win term\"><div class=\"bar\"><i></i><i></i><i></i></div><pre>{lines}</pre></div>")
        }
        "image" => format!("<div class=\"win\"><div class=\"bar\"><i></i><i></i><i></i></div><img src=\"{}\" alt=\"{}\"></div>", esc(&scr.src), esc(&scr.caption)),
        _ => format!(
            "<div class=\"win\"><div class=\"bar\"><i></i><i></i><i></i></div><iframe sandbox=\"\" loading=\"lazy\" srcdoc=\"{}\"></iframe></div>",
            esc(&format!("<!doctype html><meta charset=\"utf-8\"><style>body{{margin:0;font-family:system-ui,sans-serif}}</style>{}", scr.body))
        ),
    };
    format!("<figure class=\"screen\">{tag}{inner}{cap}</figure>")
}

/// 章の始めのスライドの長さ（ミリ秒）。
fn chapter_ms(c: &Chapter) -> i64 {
    ((c.title.chars().count() + c.narration.chars().count()) as i64 * 160).max(4000) + 800
}

fn render(d: &Demo, digest: &str, story: Option<&spec::Story>, audios: &[Option<String>], titles: &std::collections::BTreeMap<String, String>) -> String {
    let audio_attr = |i: usize| audios.get(i).cloned().flatten().map(|a| format!(" data-audio=\"{}\"", esc(&a))).unwrap_or_default();
    let kind_label = d.kind_label();
    let story_html = story
        .map(|st| {
            format!(
                "<p class=\"story\"><span class=\"ask\">頼まれたこと</span><b>{}</b>として、<b>{}</b>。<br>なぜなら、{}。</p>",
                esc(&st.who),
                esc(&st.want),
                esc(st.so_that.trim_end_matches('。'))
            )
        })
        .unwrap_or_default();
    let mut slides = String::new();
    let mut chapter_no = 0;
    for (k, page) in d.pages().into_iter().enumerate() {
        let i = match page {
            Page::Cover => {
                slides += &format!(
                    "<section class=\"slide title-slide\" data-ms=\"5000\"{}><p class=\"kind\">{}</p><h1>{}</h1><p class=\"summary\">{}</p>{story_html}</section>",
                    audio_attr(k),
                    esc(&kind_label),
                    esc(&d.title),
                    esc(&d.summary)
                );
                continue;
            }
            Page::Chapter(c) => {
                chapter_no += 1;
                let c = &d.chapters[c];
                let name = titles.get(&c.story).cloned().unwrap_or_default();
                slides += &format!(
                    "<section class=\"slide chapter-slide\" data-ms=\"{}\"{}><p class=\"kind\">第 {chapter_no} 章</p><h1>{}</h1><p class=\"problem\">{}</p><p class=\"more\">ストーリー：{}　<a href=\"{}\">このストーリーのデモを詳しく見る →</a></p></section>",
                    chapter_ms(c),
                    audio_attr(k),
                    esc(&c.title),
                    esc(&c.narration),
                    esc(if name.is_empty() { &c.story } else { &name }),
                    esc(&format!("story-{}.html", c.story))
                );
                continue;
            }
            Page::Scene(i) => i,
        };
        let sc = &d.scenes[i];
        let k_attr = audio_attr(k);
        let points: String = if sc.points.is_empty() {
            String::new()
        } else {
            format!("<ul class=\"points\">{}</ul>", sc.points.iter().enumerate().map(|(j, p)| format!("<li style=\"--j:{j}\">{}</li>", esc(p))).collect::<String>())
        };
        let screens = match (&sc.before, &sc.screen) {
            (Some(b), Some(a)) => format!("<div class=\"pair\">{}{}</div>", screen_html(b, "前"), screen_html(a, "後")),
            (Some(b), None) => screen_html(b, "前"),
            (None, Some(a)) => screen_html(a, ""),
            (None, None) => String::new(),
        };
        let chap = if chapter_no > 0 && !sc.story.is_empty() { format!("<span class=\"chap\">第 {chapter_no} 章</span>") } else { String::new() };
        slides += &format!(
            "<section class=\"slide\" data-ms=\"{}\"{k_attr}><header><span class=\"no\">{}</span>{chap}<h2>{}</h2></header><div class=\"body\">{screens}{points}</div><p class=\"cap\">{}</p></section>",
            duration_ms(sc),
            i + 1,
            esc(&sc.title),
            esc(&sc.narration)
        );
    }
    TEMPLATE
        .replace("{{TITLE}}", &esc(&d.title))
        .replace("{{DIGEST}}", digest)
        .replace("{{CREDIT}}", &esc(&d.voice().credit))
        .replace("{{COUNT}}", &d.pages().len().to_string())
        .replace("{{SLIDES}}", &slides)
}

const TEMPLATE: &str = include_str!("demo_template.html");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_round_trip() {
        let d = Demo { title: "t".into(), kind: KIND_FULL.into(), scenes: vec![Scene { title: "s".into(), narration: "n".into(), ..Default::default() }], ..Default::default() };
        let h = render(&d, "abc123", None, &[None, Some("audio/full/x.mp3".into())], &Default::default());
        assert_eq!(embedded_digest(&h).as_deref(), Some("abc123"));
        assert!(h.contains("製品のデモ"), "旧名の full も製品のデモとして見せる");
        assert!(h.contains("data-audio=\"audio/full/x.mp3\"") && h.contains("VOICEVOX:四国めたん"), "{h}");
    }

    // 声を書かなければ四国めたん。声と気分と文が同じなら、音声のファイル名も同じ（作り直さない）。
    #[test]
    fn default_voice_and_audio_names() {
        let d = Demo { title: "題".into(), summary: "要約".into(), scenes: vec![Scene { narration: "字幕".into(), say: "よみ".into(), mood: "worried".into(), ..Default::default() }], ..Default::default() };
        let v = d.voice();
        assert_eq!((v.speaker.as_str(), v.credit.as_str(), v.speed), ("2", "VOICEVOX:四国めたん", 1.0));
        assert_eq!(d.lines(), vec![("題。要約".to_string(), "bright".to_string()), ("よみ".to_string(), "worried".to_string())]);
        assert_eq!(audio_name(&v, "normal", "よみ"), audio_name(&v, "normal", "よみ"));
        assert_ne!(audio_name(&v, "normal", "よみ"), audio_name(&v, "normal", "字幕"));
        assert_ne!(audio_name(&v, "normal", "よみ"), audio_name(&v, "bright", "よみ"), "気分が違えば作り直す");
        let refs = audio_refs("demo/full.yaml", &d);
        assert!(refs[1].starts_with("audio/full/") && refs[1].ends_with(".mp3"), "{refs:?}");
    }

    // 音声は git から外す：demo/.gitignore を置き、案件が書き換えたものは上書きしない。
    #[test]
    fn audio_is_ignored_by_git() {
        let dir = crate::check::TempDir::new("sdh-demo-").unwrap();
        let d = dir.path().join(DEMO_DIR);
        ignore_audio(&d);
        let g = std::fs::read_to_string(d.join(".gitignore")).unwrap();
        assert!(g.lines().any(|l| l == "audio/"), "{g}");
        std::fs::write(d.join(".gitignore"), "audio/\nmine/\n").unwrap();
        ignore_audio(&d);
        assert_eq!(std::fs::read_to_string(d.join(".gitignore")).unwrap(), "audio/\nmine/\n");
    }

    fn spec_with(files: &[(&str, &str)]) -> (crate::check::TempDir, Spec) {
        let td = crate::check::TempDir::new("sdh-demo-").unwrap();
        let mut all = vec![
            ("spec/harness.yaml", "format: sdh/harness@1\n"),
            ("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n"),
            ("spec/strategic/context-map.yaml", "format: sdh/context-map@1\nname: 貸出\ncontexts:\n  - { name: a, title: 貸出 }\n"),
            ("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\nas: 司書\nwant: 期限切れを見たい\nso_that: 督促のため\n"),
            ("spec/stories/STORY-0002.yaml", "format: sdh/story@1\nid: STORY-0002\nas: 利用者\nwant: 予約したい\nso_that: 確実に借りるため\n"),
            ("spec/features/FEAT-0001.yaml", "format: sdh/feature@1\nid: FEAT-0001\ntitle: 一覧\nstories: [STORY-0001]\nrequirements:\n  - { id: REQ-0001-01, ears: 出す, rationale: r, touches: { context: a } }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }\n"),
            ("spec/features/FEAT-0002.yaml", "format: sdh/feature@1\nid: FEAT-0002\ntitle: 予約\nstories: [STORY-0002]\nrequirements:\n  - { id: REQ-0002-01, ears: 予約する, rationale: r, touches: { context: a } }\nacceptance:\n  - { id: AC-0002-01, requirement: REQ-0002-01, given: g, when: w, then: t }\n"),
        ];
        all.extend_from_slice(files);
        for (p, c) in all {
            let p = td.path().join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c).unwrap();
        }
        let s = crate::spec::load(td.path()).unwrap().0;
        (td, s)
    }

    fn demo(kind: &str, story: &str, edition: &str) -> Demo {
        Demo {
            format: DEMO_FORMAT.into(),
            kind: kind.into(),
            story: story.into(),
            edition: edition.into(),
            title: "t".into(),
            scenes: vec![Scene { title: "s".into(), narration: "n".into(), ..Default::default() }],
            ..Default::default()
        }
    }

    // 台本の置き場所は種類で決まる：製品は demo/product.yaml、ストーリーは demo/story-<STORY>.yaml、初期版は -initial。
    #[test]
    fn script_places_by_kind() {
        let (_td, s) = spec_with(&[]);
        assert!(validate(&s, "demo/product.yaml", &demo(KIND_PRODUCT, "", "")).is_empty());
        assert!(validate(&s, "demo/full.yaml", &demo(KIND_FULL, "", "")).is_empty(), "旧名の full も読む");
        assert!(validate(&s, "demo/story-STORY-0001.yaml", &demo(KIND_STORY, "STORY-0001", "")).is_empty());
        assert!(validate(&s, "demo/story-STORY-0001-initial.yaml", &demo(KIND_STORY, "STORY-0001", EDITION_INITIAL)).is_empty());
        assert!(!validate(&s, "demo/story-STORY-0001.yaml", &demo(KIND_STORY, "STORY-0001", EDITION_INITIAL)).is_empty(), "初期版は -initial に置く");
        assert!(!validate(&s, "demo/story-x.yaml", &demo(KIND_STORY, "", "")).is_empty(), "story が要る");
        assert!(!validate(&s, "demo/product.yaml", &demo(KIND_PRODUCT, "", EDITION_INITIAL)).is_empty(), "edition はストーリーのデモだけ");
        let mut d = demo(KIND_PRODUCT, "", "");
        d.scenes[0].story = "STORY-9999".into();
        assert!(validate(&s, "demo/product.yaml", &d).iter().any(|p| p.contains("STORY-9999")));
    }

    // 製品のデモは、機能につながるすべてのストーリーにスライドで触れる（触れていないストーリーを status に出す）。
    #[test]
    fn product_demo_covers_every_story() {
        let (_td, s) = spec_with(&[(
            "demo/product.yaml",
            "format: sdh/demo@1\nkind: product\ntitle: 製品\nchapters:\n  - { story: STORY-0001, title: 章, narration: 困っていた }\nscenes:\n  - { title: a, story: STORY-0001, narration: b }\n",
        )]);
        let ps = demo_problems(&s);
        assert!(ps.iter().any(|p| p.contains("STORY-0002 のスライドがありません")), "{ps:?}");
        assert!(!ps.iter().any(|p| p.contains("STORY-0001 のスライド")), "{ps:?}");
    }

    // 変更要求が影響するストーリー：もとのストーリーを先に、affects からたどった機能のストーリーも入る。
    #[test]
    fn change_reaches_every_affected_story() {
        let (_td, s) = spec_with(&[(
            "spec/changes/CHG-0001.yaml",
            "format: sdh/change@1\nid: CHG-0001\ntitle: t\nstory: STORY-0002\nsources: [OBS-0001]\nkind: modify\naffects: [REQ-0001-01, FEAT-0002]\nrationale: r\n",
        )]);
        assert_eq!(change_stories(&s, "CHG-0001"), vec!["STORY-0002".to_string(), "STORY-0001".to_string()]);
        assert!(change_stories(&s, "CHG-9999").is_empty());
    }

    #[test]
    fn replace_src_only_touches_src() {
        let t = "a: assets/top.png\nscreen: { kind: image, src: assets/top.png, caption: x }\nbefore:\n  src: \"assets/top.png\"\n  src: assets/top.png.bak\n";
        let r = replace_src(t, "assets/top.png", "assets/initial/S/top.png");
        assert_eq!(r, "a: assets/top.png\nscreen: { kind: image, src: assets/initial/S/top.png, caption: x }\nbefore:\n  src: \"assets/initial/S/top.png\"\n  src: assets/top.png.bak\n");
    }

    // ストーリーのデモを初めて書き直すと、HEAD の版を初期版として残す（画像も写す）。2 回目以降は残さない。
    #[test]
    fn initial_edition_is_kept_once() {
        let td = crate::check::TempDir::new("sdh-demo-init-").unwrap();
        let root = td.path();
        let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(root).args(args).output().unwrap().status.success(), "git {args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@example.invalid"]);
        git(&["config", "user.name", "t"]);
        std::fs::create_dir_all(root.join("demo/assets")).unwrap();
        let v1 = "format: sdh/demo@1\nkind: story\nstory: STORY-0001\ntitle: 一\nscenes:\n  - { title: a, narration: b, screen: { kind: image, src: assets/top.png } }\n";
        std::fs::write(root.join("demo/story-STORY-0001.yaml"), v1).unwrap();
        std::fs::write(root.join("demo/assets/top.png"), b"old").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-qm", "v1"]);
        // 書き直す前（HEAD と同じ）は残さない
        assert_eq!(snapshot_initial(root, "demo/story-STORY-0001.yaml", "STORY-0001", v1.as_bytes()).unwrap(), None);
        let v2 = v1.replace("title: 一", "title: 二");
        std::fs::write(root.join("demo/assets/top.png"), b"new").unwrap();
        let got = snapshot_initial(root, "demo/story-STORY-0001.yaml", "STORY-0001", v2.as_bytes()).unwrap();
        assert_eq!(got.as_deref(), Some("demo/story-STORY-0001-initial.yaml"));
        let init = std::fs::read_to_string(root.join("demo/story-STORY-0001-initial.yaml")).unwrap();
        let d: Demo = crate::yaml::from_str(&init).unwrap();
        assert!(d.is_initial() && d.title == "一", "{init}");
        assert_eq!(d.scenes[0].screen.as_ref().unwrap().src, "assets/initial/STORY-0001/top.png");
        assert_eq!(std::fs::read(root.join("demo/assets/initial/STORY-0001/top.png")).unwrap(), b"old", "画像は HEAD の版を写す");
        // 初期版がもうあれば、残さない（2 回目以降の版は git の履歴で見る）
        assert_eq!(snapshot_initial(root, "demo/story-STORY-0001.yaml", "STORY-0001", b"x").unwrap(), None);
    }

    // 製品のデモ：ストーリーが替わるスライドの前に章の始めを挟み、章の困りごとは worried で読む。章が無いストーリーはエラー。
    #[test]
    fn product_chapters() {
        let (_td, s) = spec_with(&[]);
        let mut d = demo(KIND_PRODUCT, "", "");
        d.scenes = vec![
            Scene { title: "製品".into(), narration: "これは何か".into(), ..Default::default() },
            Scene { title: "a".into(), story: "STORY-0001".into(), narration: "n1".into(), mood: "bright".into(), ..Default::default() },
            Scene { title: "b".into(), story: "STORY-0001".into(), narration: "n2".into(), ..Default::default() },
            Scene { title: "c".into(), story: "STORY-0002".into(), narration: "n3".into(), ..Default::default() },
        ];
        let errs = validate(&s, "demo/product.yaml", &d);
        assert!(errs.iter().any(|e| e.contains("STORY-0001 の章")) && errs.iter().any(|e| e.contains("STORY-0002 の章")), "{errs:?}");
        d.chapters = vec![
            Chapter { story: "STORY-0001".into(), title: "期限切れ".into(), narration: "督促が漏れていた".into(), ..Default::default() },
            Chapter { story: "STORY-0002".into(), title: "予約".into(), narration: "借りられなかった".into(), ..Default::default() },
        ];
        assert!(validate(&s, "demo/product.yaml", &d).is_empty(), "{:?}", validate(&s, "demo/product.yaml", &d));
        assert_eq!(d.pages(), vec![Page::Cover, Page::Scene(0), Page::Chapter(0), Page::Scene(1), Page::Scene(2), Page::Chapter(1), Page::Scene(3)]);
        let l = d.lines();
        assert_eq!(l[2], ("期限切れ。督促が漏れていた".to_string(), "worried".to_string()));
        assert_eq!(l[3].1, "bright");
        let h = render(&d, "x", None, &vec![None; l.len()], &Default::default());
        assert!(h.contains("第 2 章") && h.contains("href=\"story-STORY-0001.html\"") && h.contains(&format!("1 / {}", l.len())), "{h}");
        // 離れた所に同じストーリーのスライドがあればエラー
        d.scenes.push(Scene { title: "d".into(), story: "STORY-0001".into(), narration: "n4".into(), ..Default::default() });
        assert!(validate(&s, "demo/product.yaml", &d).iter().any(|e| e.contains("まとめて並べます")));
        d.scenes.pop();
        d.scenes[1].mood = "angry".into();
        assert!(validate(&s, "demo/product.yaml", &d).iter().any(|e| e.contains("mood")));
    }

    // 製品のデモのスライドは、ストーリーのデモのスライドを from で指して使える。指した先が変われば、HTML は古くなる。
    #[test]
    fn product_scene_from_story_demo() {
        let story = "format: sdh/demo@1\nkind: story\nstory: STORY-0001\ntitle: t\nscenes:\n  - { title: 一, narration: 最初, mood: worried }\n  - { title: 二, narration: 次, points: [p] }\n";
        let product = "format: sdh/demo@1\nkind: product\ntitle: 製品\nchapters:\n  - { story: STORY-0001, title: 章, narration: 困っていた }\nscenes:\n  - { from: { story: STORY-0001, scene: 2 }, mood: bright }\n";
        let (td, s) = spec_with(&[("demo/story-STORY-0001.yaml", story), ("demo/product.yaml", product)]);
        let l = load_demo(td.path(), "demo/product.yaml").unwrap();
        let sc = &l.demo.scenes[0];
        assert_eq!((sc.title.as_str(), sc.narration.as_str(), sc.story.as_str(), sc.mood.as_str(), sc.points.len()), ("二", "次", "STORY-0001", "bright", 1));
        assert!(validate(&s, "demo/product.yaml", &l.demo).is_empty());
        std::fs::write(td.path().join("demo/story-STORY-0001.yaml"), story.replace("narration: 次", "narration: 次の")).unwrap();
        assert_ne!(load_demo(td.path(), "demo/product.yaml").unwrap().digest, l.digest, "指した先が変われば指紋も変わる");
        std::fs::write(td.path().join("demo/product.yaml"), product.replace("scene: 2", "scene: 3")).unwrap();
        assert!(load_demo(td.path(), "demo/product.yaml").err().unwrap().contains("スライド 3 はありません"));
        std::fs::write(td.path().join("demo/product.yaml"), product.replace("mood: bright", "narration: x")).unwrap();
        assert!(load_demo(td.path(), "demo/product.yaml").err().unwrap().contains("from と一緒に"));
    }

    #[test]
    fn duration_from_text() {
        let sc = Scene { narration: "あ".repeat(50), ..Default::default() };
        assert_eq!(duration_ms(&sc), 8800);
        let sc = Scene { narration: "短い".into(), seconds: 3, ..Default::default() };
        assert_eq!(duration_ms(&sc), 3000);
    }
}
