//! サーバーが返す、図の読み上げの音声。

use std::sync::mpsc::channel;
use std::time::Duration;

use sdh::showcase::application::figure_audio::{FigureAudio, IDLE_LIMIT};
use sdh::showcase::domain::speech::Speech;
use sdh::showcase::domain::voice_engine::EngineRequest;

use super::running::*;
use super::tools::FakeTools;
use super::voicevox::{Behavior, FakeVoicevox, Request};
use crate::support::Workspace;

#[test]
fn ac_0019_31_audio_is_made_once() {
    let c = whole();
    let voicevox = FakeVoicevox::start(Behavior::default());
    let server = Server::start_with(&c.0, only_git(), &["--no-open", "--url", &voicevox.url()]);
    let url = audio_urls(&server.page("/spec/")).remove(0);
    let (first, second) = (server.get(&url), server.get(&url));
    assert_eq!((first.status, second.status), (200, 200));
    assert!(first.head.contains("\r\nContent-Type: audio/wav") && first == second);
    let made = voicevox.take().iter().filter(|request| matches!(request, Request::Synthesis { .. })).count();
    println!("実際: 音声合成の要求={made} 回");
    assert_eq!(made, 1);
    assert_eq!(std::fs::read(c.0.join(&format!(".sdh/explain{url}"))).unwrap(), first.body);
    assert!(c.0.read(".sdh/explain/.gitignore").lines().any(|line| line == "audio/"));
}

#[test]
fn ac_0019_32_failure_is_remembered() {
    let c = whole();
    let mark = Workspace::empty();
    // 要求を数えるため、応答しないサーバーではなく、起動しようとしたコマンドを数える
    let tools = only_git().with("podman", "[ \"$1\" = info ]");
    let voicevox = FakeVoicevox::start(Behavior { while_exists: Some(mark.join("none")), ..Behavior::default() });
    let server = Server::start_with(&c.0, tools, &["--no-open", "--wait", "0", "--url", &voicevox.url()]);
    let url = audio_urls(&server.page("/spec/")).remove(0);
    let first = server.get(&url);
    let after_first = calls(&server.tools);
    let second = server.get(&url);
    println!("実際: 理由={}", first.text());
    assert_eq!([first.status, second.status, server.get("/spec/").status], [503, 503, 200]);
    assert!(!after_first.is_empty());
    assert_eq!(calls(&server.tools), after_first);
    assert!(server.stderr().contains(first.text().lines().next().unwrap()));
}

#[test]
fn ac_0019_33_audio_of_no_page() {
    let c = whole();
    let voicevox = FakeVoicevox::start(Behavior::default());
    let server = Server::start_with(&c.0, only_git(), &["--no-open", "--url", &voicevox.url()]);
    server.page("/spec/");
    assert_eq!(server.get("/audio/0123456789abcdef.wav").status, 404);
    let requests = voicevox.take();
    println!("実際: VOICEVOX への要求={requests:?}");
    assert!(requests.is_empty());
}

#[test]
fn ac_0019_61_stored_audio() {
    let c = whole();
    c.0.write(".sdh/explain/audio/0123456789abcdef.wav", "作ってある音声");
    let voicevox = FakeVoicevox::start(Behavior::default());
    let server = Server::start_with(&c.0, only_git(), &["--no-open", "--url", &voicevox.url()]);
    assert_eq!(server.page("/audio/0123456789abcdef.wav"), "作ってある音声");
    assert!(voicevox.take().is_empty());
}

/// 音声を 1 つ作ってから、使っていない時間が limit を過ぎたことにして、停止するかを調べる。
fn is_stopped_after(tools: &FakeTools, voicevox: &FakeVoicevox, limit: Duration) -> bool {
    let w = Workspace::empty();
    let (log, lines) = channel();
    let request = EngineRequest::new(&voicevox.url(), "", Duration::from_secs(20)).unwrap();
    let audio = FigureAudio::new(w.path(), request, tools.environment(), log);
    let name = "0123456789abcdef.wav";
    audio.remember([(name.to_string(), Speech { speaker: "2".into(), speed: 1.0, say: "朝の一覧".into() })]);
    audio.wav(name).unwrap();
    audio.stop_if_idle(limit);
    println!("実際: 端末の行={:#?}", lines.try_iter().collect::<Vec<_>>());
    tools.calls().iter().any(|call| call == "podman stop sdh-voicevox")
}

/// 70 秒待つ代わりに、使っていない時間の上限を変えて確かめる。
#[test]
fn ac_0019_34_only_own_engine_is_stopped() {
    println!("実際: 停止するまでの時間={IDLE_LIMIT:?}");
    assert_eq!(IDLE_LIMIT, Duration::from_secs(60));
    let own = || {
        let tools = FakeTools::none().runtime("podman");
        let voicevox = FakeVoicevox::start(Behavior { while_exists: Some(tools.running()), ..Behavior::default() });
        (tools, voicevox)
    };
    let (tools, voicevox) = own();
    assert!(!is_stopped_after(&tools, &voicevox, IDLE_LIMIT));
    let (tools, voicevox) = own();
    assert!(is_stopped_after(&tools, &voicevox, Duration::ZERO));
    // 人が起動したもの：初めから応答する
    let (tools, voicevox) = (FakeTools::none().runtime("podman"), FakeVoicevox::start(Behavior::default()));
    assert!(!is_stopped_after(&tools, &voicevox, Duration::ZERO));
}
