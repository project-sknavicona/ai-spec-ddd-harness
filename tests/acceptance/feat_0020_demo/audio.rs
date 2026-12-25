//! 読み上げの音声：作る文、使い回し、作れないとき、VOICEVOX へ送る内容。

use sdh::showcase::domain::demo_place::audio_file;
use sdh::showcase::domain::demo_source::load_script;

use super::super::support::{Output, Workspace};
use super::project::*;
use super::tools::FakeTools;
use super::voicevox::{Behavior, FakeVoicevox, QUERY, Request};

/// 起動の手段が何も無い環境で、VOICEVOX の URL を指定して実行する。
fn run_at(w: &Workspace, url: &str, args: &[&str]) -> Output {
    run_with(w, &FakeTools::none().environment(), &[&["--url", url], args].concat())
}

/// 動いていない VOICEVOX の URL。サーバーを終わらせたばかりのポートを使う。
fn dead_url() -> String {
    FakeVoicevox::start(Behavior::default()).url()
}

/// 台本の、文と音声のファイル。
fn audio_of(w: &Workspace, script: &str) -> Vec<(String, String)> {
    let speeches = load_script(&loaded(w).files(), script).unwrap().script.speeches();
    speeches.into_iter().map(|speech| (speech.say.clone(), audio_file(script, &speech))).collect()
}

fn mp3_files(w: &Workspace) -> Vec<String> {
    let files = w.files().into_iter().filter(|path| path.starts_with("demo/audio/")).collect();
    println!("実際: 音声のファイル={files:?}");
    files
}

#[test]
fn ac_0020_23_incremental() {
    let (w, server) = (project(), FakeVoicevox::start(Behavior::default()));
    w.write(PRODUCT, narrated("一つ目。二つ目。"));
    run_at(&w, &server.url(), &[PRODUCT]);
    assert_eq!(server.take().iter().filter(|r| matches!(r, Request::Synthesis { .. })).count(), 3, "表紙と 2 つのセリフ");
    let before = mp3_files(&w);
    let old = audio_of(&w, PRODUCT).into_iter().find(|(say, _)| say == "二つ目。").unwrap().1;
    assert!(before.contains(&old));

    w.write(PRODUCT, narrated("一つ目。書き換えた。"));
    let out = run_at(&w, &server.url(), &[PRODUCT]);
    let made: Vec<Request> = server.take().into_iter().filter(|r| matches!(r, Request::Synthesis { .. })).collect();
    println!("実際: 音声合成の要求={made:?}");
    assert!(made.len() == 1 && matches!(&made[0], Request::Synthesis { body } if body.contains("書き換えた。")));
    let after = mp3_files(&w);
    assert!(!after.contains(&old) && after.len() == 3);
    assert_eq!(out.code, 0);
}

#[test]
fn ac_0020_24_share() {
    let (w, server) = (project(), FakeVoicevox::start(Behavior::default()));
    w.write(STORY, story(SCENE)).write(PRODUCT, product(&format!("{CHAPTER}{FROM_STORY}")));
    let file = |script: &str| audio_of(&w, script).into_iter().find(|(say, _)| say == "一覧を開く。").unwrap().1;
    let (from, to) = (file(STORY), file(PRODUCT));
    w.write(&from, "使い回す音声");
    let out = run_at(&w, &server.url(), &[PRODUCT]);
    let copied = w.read(&to);
    println!("実際: {to} の内容={copied}");
    assert_eq!((copied.as_str(), out.code), ("使い回す音声", 0));
    assert!(!server.texts().contains(&"一覧を開く。".to_string()));
}

#[test]
fn ac_0020_25_gitignore() {
    let server = FakeVoicevox::start(Behavior::default());
    let ignore = "demo/.gitignore";
    let w = project();
    w.write(PRODUCT, product(SCENE));
    run(&w, &["--no-voice"]);
    assert!(!has(&w, ignore), "--no-voice では作らない");
    run_at(&w, &server.url(), &[]);
    println!("実際: 作った内容={}", w.read(ignore));
    assert!(w.read(ignore).lines().any(|line| line == "audio/"));
    w.write(ignore, "x");
    run_at(&w, &server.url(), &[]);
    println!("実際: 元からあった内容={}", w.read(ignore));
    assert_eq!(w.read(ignore), "x");
}

#[test]
fn ac_0020_26_subtitle_only() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let out = run_at(&w, &dead_url(), &[PRODUCT]);
    assert!(out.stdout.contains("音声を作れません") && out.stdout.contains("字幕だけで進みます"));
    assert_eq!((has(&w, "demo/product.html"), out.code), (true, 1));
}

#[test]
fn ac_0020_27_partial_audio() {
    let failing = "二つ目。".to_string();
    for behavior in [Behavior { refused: failing.clone(), ..Default::default() }, Behavior { cut: failing.clone(), ..Default::default() }] {
        let (w, server) = (project(), FakeVoicevox::start(behavior));
        w.write(PRODUCT, narrated("一つ目。二つ目。"));
        let out = run_at(&w, &server.url(), &[PRODUCT]);
        let mut want: Vec<String> = audio_of(&w, PRODUCT).into_iter().filter(|(say, _)| *say != failing).map(|(_, file)| file).collect();
        want.sort();
        assert_eq!((mp3_files(&w), want.len(), out.code), (want, 2, 1));
    }
}

/// 音声を作り、VOICEVOX が受け取った文を返す。
fn requested(content: &str) -> (Workspace, Vec<String>) {
    let (w, server) = (project(), FakeVoicevox::start(Behavior::default()));
    w.write(PRODUCT, content);
    assert_eq!(run_at(&w, &server.url(), &[PRODUCT]).code, 0);
    let texts = server.texts();
    (w, texts)
}

#[test]
fn ac_0020_28_spaces() {
    let (_, texts) = requested(&narrated("PC を何台も使う。Claude Code の設定"));
    // 文は「。」で分けて送る
    assert!(texts.join("").ends_with("PCを何台も使う。Claude Codeの設定"));
}

#[test]
fn ac_0020_29_query() {
    let (w, server) = (project(), FakeVoicevox::start(Behavior::default()));
    w.write(PRODUCT, product(&format!("voice: {{ speaker: \"2\", speed: 1.2, credit: \"VOICEVOX:四国めたん\" }}\n{SCENE}")));
    assert_eq!(run_at(&w, &server.url(), &[PRODUCT]).code, 0);
    let bodies: Vec<String> =
        server.take().into_iter().filter_map(|r| if let Request::Synthesis { body } = r { Some(body) } else { None }).collect();
    println!("実際: synthesis の本文={bodies:?}");
    let want = QUERY.replace("\"speedScale\":1.0", "\"speedScale\":1.2").replace("24000", "16000");
    assert_eq!(bodies.last().unwrap(), &format!("{{{want},\"kana\":\"一覧を開く。\"}}"));
}

#[test]
fn ac_0020_30_readings() {
    let readings = "readings:\n  - { word: 督促, say: とくそく }\n  - { word: 督促状, say: とくそくじょう }\n";
    let (w, texts) = requested(&product(&format!("{readings}scenes:\n  - title: 一覧\n    narration: 督促状を出す。\n")));
    assert!(texts.contains(&"とくそくじょうを出す。".to_string()));
    let page = w.read("demo/product.html");
    let subtitle = page.contains("督促状を出す。");
    println!("実際: 字幕に督促状があるか={subtitle}、読みが画面にあるか={}", page.contains("とくそく"));
    assert!(subtitle && !page.contains("とくそくじょう"));
}

#[test]
fn ac_0020_50_share_no_engine() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    for (_, file) in audio_of(&w, PRODUCT) {
        w.write(&file.replace("audio/product/", "audio/other/"), "MP3");
    }
    let out = run_at(&w, &dead_url(), &[PRODUCT]);
    assert!(mp3_files(&w).iter().all(|file| file.starts_with("demo/audio/other/")));
    assert!(out.stdout.contains("音声を作れません") && out.code == 1);
}

#[test]
fn ac_0020_51_one_search() {
    let w = project();
    w.write(PRODUCT, product(SCENE)).write(STORY, story(SCENE));
    let tools = FakeTools::none().broken_runtime("podman").broken_runtime("docker");
    let out = run_with(&w, &tools.environment(), &["--url", &dead_url()]);
    // 起動を試みるたびに、実行環境を 1 回ずつ調べる
    assert_eq!(tools.calls(), ["podman info", "docker info"]);
    assert_eq!(out.stderr.matches("起動します").count(), 1);
    assert!(has(&w, "demo/product.html") && has(&w, "demo/story-STORY-0001.html") && out.code == 1);
}

#[test]
fn ac_0020_52_say() {
    let readings = "readings: [{ word: 督促, say: とくそく }]\n";
    let (_, texts) = requested(&product(&format!(
        "{readings}scenes:\n  - title: 一覧\n    lines: [{{ text: 督促を出す。, say: 督促をだす。 }}]\n"
    )));
    assert_eq!(texts.last().unwrap(), "督促をだす。");
}

#[test]
fn ac_0020_58_speed_default() {
    for speed in ["0", "-1"] {
        let (w, server) = (project(), FakeVoicevox::start(Behavior::default()));
        w.write(PRODUCT, product(&format!("voice: {{ speaker: \"2\", speed: {speed}, credit: \"VOICEVOX:四国めたん\" }}\n{SCENE}")));
        run_at(&w, &server.url(), &[PRODUCT]);
        let bodies: Vec<String> =
            server.take().into_iter().filter_map(|r| if let Request::Synthesis { body } = r { Some(body) } else { None }).collect();
        println!("実際: speed が {speed} のときの synthesis の本文={bodies:?}");
        assert!(!bodies.is_empty() && bodies.iter().all(|body| body.contains("\"speedScale\":1,") || body.contains("\"speedScale\":1.0,")));
    }
}
