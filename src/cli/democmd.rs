//! sdh demo：デモ（お披露目）の台本（demo/*.yaml）から、HTML と CSS だけでできた軽いデモ（demo/*.html）を作る。
//!
//! 台本は AI が書き、HTML は sdh が台本から機械的に作る。動画のファイル（mp4 など）は作らない。
//! git で管理できるよう、1 つの HTML に収め、画面の写しは HTML の断片・端末の出力・画像（demo/ の下）のどれかで書く。
//! 読み上げの音声は、VOICEVOX で場面ごとに作り、MP3 にして demo/audio/<台本の名前>/ に置く。音声はコミットしない
//! （demo/.gitignore で外す。履歴が太るため）。台本と HTML はコミットする。音声の無い手元では、sdh demo で作り直す。
//! 声の既定は冥鳴ひまり（クレジット「VOICEVOX:冥鳴ひまり」を、ページに常に出す）。音声が無い場面は、字幕だけで進む。
//!
//! 台本は 2 種類：
//!   - full：出来上がったもの全体を説明する（demo/full.yaml。作業のたびに書き直す）
//!   - change：変更要求で変わったところだけを説明する（demo/change-<CHG>.yaml。承認した後は書き直さない）

use std::path::Path;

use super::flags::Flags;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, Io, report_err, root_of};
use crate::spec::{self, Spec};
use crate::util::{glob, join, sha256_hex};

pub const DEMO_FORMAT: &str = "sdh/demo@1";
pub const DEMO_DIR: &str = "demo";
pub const KIND_FULL: &str = "full";
pub const KIND_CHANGE: &str = "change";
pub const AUDIO_DIR: &str = "audio";

/// デモで使ってよい声（音声の利用規約を確かめたもの。NOTICE.md）。クレジットで指す。
pub const CONFIRMED_CREDITS: &[&str] = &["VOICEVOX:冥鳴ひまり", "VOICEVOX:ずんだもん", "VOICEVOX:四国めたん"];
/// 声の既定：冥鳴ひまり（ノーマル）。
pub const DEFAULT_SPEAKER: &str = "14";
pub const DEFAULT_CREDIT: &str = "VOICEVOX:冥鳴ひまり";

/// 読み上げる声。省くと冥鳴ひまり。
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

/// デモの台本。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Demo {
    pub format: String,
    /// full / change
    pub kind: String,
    /// 変更要求の ID（change のとき）
    pub change: String,
    /// もとになったストーリー（任意）
    pub story: String,
    pub title: String,
    /// 最初の画面に出す 1〜2 文（何を作ったか）
    pub summary: String,
    pub voice: Option<DemoVoice>,
    pub scenes: Vec<Scene>,
}

/// 場面 1 つ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub title: String,
    /// 字幕（読み上げる文）
    pub narration: String,
    /// 読み（字幕と読みが違うときだけ。英字・記号の読みなど）
    pub say: String,
    /// 場面の長さ（秒）。省くと、字幕の長さから決める
    pub seconds: i64,
    /// 箇条で出す要点（任意）
    pub points: Vec<String>,
    /// 変更の解説で、前と後を並べるときの「前」の画面（任意）
    pub before: Option<Screen>,
    pub screen: Option<Screen>,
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
    narration: String = "narration",
    say: String = "say",
    seconds: i64 = "seconds",
    points: Vec<String> = "points",
    before: Option<Screen> = "before",
    screen: Option<Screen> = "screen",
});
crate::yaml_struct!(Demo {
    format: String = "format",
    kind: String = "kind",
    change: String = "change",
    story: String = "story",
    title: String = "title",
    summary: String = "summary",
    voice: Option<DemoVoice> = "voice",
    scenes: Vec<Scene> = "scenes",
});

impl Demo {
    /// 使う声（書いていなければ冥鳴ひまり）。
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

    /// ページの順（表紙、場面…）に、読み上げる文。
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("{}。{}", self.title.trim_end_matches('。'), self.summary)];
        for sc in &self.scenes {
            out.push(if sc.say.trim().is_empty() { sc.narration.clone() } else { sc.say.clone() });
        }
        out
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

/// 1 つの文の音声のファイル名。声と文と速さから決める（同じなら作り直さない）。
pub fn audio_name(v: &DemoVoice, text: &str) -> String {
    format!("{}.mp3", &sha256_hex(format!("{}\n{}\n{}", v.speaker, v.speed, text).as_bytes())[..16])
}

/// 台本の文ごとの音声の、HTML からの相対の場所（demo/ から見た場所）。
fn audio_refs(script: &str, d: &Demo) -> Vec<String> {
    let v = d.voice();
    let dir = audio_dir(script);
    let rel = dir.strip_prefix(&format!("{DEMO_DIR}/")).unwrap_or(&dir).to_string();
    d.lines().iter().map(|t| format!("{rel}/{}", audio_name(&v, t))).collect()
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

pub fn full_script() -> String {
    format!("{DEMO_DIR}/{KIND_FULL}.yaml")
}

/// 台本の形を確かめる。問題の一覧を返す（無ければ空）。
pub fn validate(s: &Spec, rel: &str, d: &Demo) -> Vec<String> {
    let mut out = vec![];
    if d.format != DEMO_FORMAT {
        out.push(format!("format は {DEMO_FORMAT} です"));
    }
    match d.kind.as_str() {
        KIND_FULL => {
            if rel != full_script() {
                out.push(format!("全体のデモ（kind: full）の台本は {} に置きます", full_script()));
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
        _ => out.push("kind は full（全体）か change（変更点だけ）です".into()),
    }
    if !d.story.is_empty() && !s.stories.iter().any(|x| x.value.id == d.story) {
        out.push(format!("ストーリー {} はありません", d.story));
    }
    if d.title.trim().is_empty() {
        out.push("title（デモの題）が要ります".into());
    }
    if d.scenes.is_empty() {
        out.push("scenes（場面）が 1 つも無い".into());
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
        let at = format!("場面 {}", i + 1);
        if sc.title.trim().is_empty() {
            out.push(format!("{at}：title が要ります"));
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

fn load_demo(root: &Path, rel: &str) -> Result<(Demo, Vec<u8>), String> {
    let b = std::fs::read(join(root, rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    let d: Demo = crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    Ok((d, b))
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
            Ok((d, b)) => {
                let ps = validate(s, &rel, &d);
                if !ps.is_empty() {
                    out.push(format!("{rel}：{}", ps.join("／")));
                    continue;
                }
                let html = html_path(&rel);
                match std::fs::read_to_string(join(&s.root, &html)) {
                    Err(_) => out.push(format!("{html} がありません（sdh demo {rel} で作る）")),
                    Ok(h) if embedded_digest(&h).as_deref() != Some(digest(&b).as_str()) => out.push(format!("{html} が台本より古い（sdh demo {rel} で作り直す）")),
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
        .bool("no-voice", "音声を作らない（音声の無い場面は字幕だけで進む。--check では音声を確かめない）")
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
        let _ = writeln!(io.stdout, "デモの台本はまだありません（{} か {}）", full_script(), change_script("<CHG>"));
        return EXIT_OK;
    }
    let mut failed = false;
    let no_voice = fs.flag("no-voice");
    // VOICEVOX は、作る音声があるときに 1 回だけ探す（起動したら、最後に止める）
    let mut vv: Option<Result<crate::voice::Ready, String>> = None;
    for rel in &targets {
        let (d, b) = match load_demo(&root, rel) {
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
        let html = html_path(rel);
        if fs.flag("check") {
            let missing = if no_voice { vec![] } else { missing_audio(&root, rel, &d) };
            match std::fs::read_to_string(join(&root, &html)) {
                Ok(h) if embedded_digest(&h).as_deref() == Some(digest(&b).as_str()) && missing.is_empty() => {
                    let _ = writeln!(io.stdout, "{rel}：問題ありません（{html}）");
                }
                Ok(h) if embedded_digest(&h).as_deref() == Some(digest(&b).as_str()) => {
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
                        for (t, r2) in lines.iter().zip(refs.iter()) {
                            let p = format!("{DEMO_DIR}/{r2}");
                            if join(&root, &p).exists() {
                                continue;
                            }
                            match make_audio(&r.url, &v, t, &join(&root, &p)) {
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
                        let _ = writeln!(io.stdout, "[エラー] 音声を作れません：{e}（音声の無い場面は字幕だけで進みます）");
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
        let page = render(&d, &digest(&b), story, &audios);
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

/// 1 つの文の音声を VOICEVOX で作り、MP3 にして置く（作りかけを残さない）。
fn make_audio(u: &crate::voice::Url, v: &DemoVoice, text: &str, path: &Path) -> Result<(), String> {
    use crate::voice::{SAMPLING_RATE, audio_query, set_sampling_rate, set_speed, synthesis};
    let q = audio_query(u, &v.speaker, text).map_err(|e| format!("読みを作れません：{text}（{e}）"))?;
    let wav = synthesis(u, &v.speaker, &set_sampling_rate(&set_speed(&q, v.speed), SAMPLING_RATE)).map_err(|e| format!("音声を作れません：{text}（{e}）"))?;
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

/// 場面の長さ（ミリ秒）。書いていなければ、字幕の文字数から決める（1 文字 0.16 秒、最短 4 秒）。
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

fn render(d: &Demo, digest: &str, story: Option<&spec::Story>, audios: &[Option<String>]) -> String {
    let audio_attr = |i: usize| audios.get(i).cloned().flatten().map(|a| format!(" data-audio=\"{}\"", esc(&a))).unwrap_or_default();
    let kind_label = if d.kind == KIND_CHANGE { format!("変更点のデモ（{}）", d.change) } else { "全体のデモ".to_string() };
    let story_html = story
        .map(|st| {
            format!(
                "<p class=\"story\"><b>{}</b>として、<b>{}</b>。<br>なぜなら、{}。</p>",
                esc(&st.who),
                esc(&st.want),
                esc(st.so_that.trim_end_matches('。'))
            )
        })
        .unwrap_or_default();
    let mut slides = format!(
        "<section class=\"slide title-slide\" data-ms=\"5000\"{}><p class=\"kind\">{}</p><h1>{}</h1>{story_html}<p class=\"summary\">{}</p></section>",
        audio_attr(0),
        esc(&kind_label),
        esc(&d.title),
        esc(&d.summary)
    );
    for (i, sc) in d.scenes.iter().enumerate() {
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
        slides += &format!(
            "<section class=\"slide\" data-ms=\"{}\"{}><header><span class=\"no\">{}</span><h2>{}</h2></header><div class=\"body\">{screens}{points}</div><p class=\"cap\">{}</p></section>",
            duration_ms(sc),
            audio_attr(i + 1),
            i + 1,
            esc(&sc.title),
            esc(&sc.narration)
        );
    }
    TEMPLATE
        .replace("{{TITLE}}", &esc(&d.title))
        .replace("{{DIGEST}}", digest)
        .replace("{{CREDIT}}", &esc(&d.voice().credit))
        .replace("{{COUNT}}", &(d.scenes.len() + 1).to_string())
        .replace("{{SLIDES}}", &slides)
}

const TEMPLATE: &str = include_str!("demo_template.html");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_round_trip() {
        let d = Demo { title: "t".into(), kind: KIND_FULL.into(), scenes: vec![Scene { title: "s".into(), narration: "n".into(), ..Default::default() }], ..Default::default() };
        let h = render(&d, "abc123", None, &[None, Some("audio/full/x.mp3".into())]);
        assert_eq!(embedded_digest(&h).as_deref(), Some("abc123"));
        assert!(h.contains("全体のデモ"));
        assert!(h.contains("data-audio=\"audio/full/x.mp3\"") && h.contains("VOICEVOX:冥鳴ひまり"), "{h}");
    }

    // 声を書かなければ冥鳴ひまり。声と文が同じなら、音声のファイル名も同じ（作り直さない）。
    #[test]
    fn default_voice_and_audio_names() {
        let d = Demo { title: "題".into(), summary: "要約".into(), scenes: vec![Scene { narration: "字幕".into(), say: "よみ".into(), ..Default::default() }], ..Default::default() };
        let v = d.voice();
        assert_eq!((v.speaker.as_str(), v.credit.as_str(), v.speed), ("14", "VOICEVOX:冥鳴ひまり", 1.0));
        assert_eq!(d.lines(), vec!["題。要約".to_string(), "よみ".to_string()]);
        assert_eq!(audio_name(&v, "よみ"), audio_name(&v, "よみ"));
        assert_ne!(audio_name(&v, "よみ"), audio_name(&v, "字幕"));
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

    #[test]
    fn duration_from_text() {
        let sc = Scene { narration: "あ".repeat(50), ..Default::default() };
        assert_eq!(duration_ms(&sc), 8800);
        let sc = Scene { narration: "短い".into(), seconds: 3, ..Default::default() };
        assert_eq!(duration_ms(&sc), 3000);
    }
}
