//! 読み上げの音声：VOICEVOX に接続し（無ければ起動し）、文を音声にし、起動したものを停止する。
//! sdh demo と sdh explain が使う。判定・審査・承認の結果には関わらない（POL-0801-NO-JUDGE）。
//!
//! ```no_run
//! use std::time::Duration;
//! use sdh::showcase::application::voice;
//! use sdh::showcase::domain::{speech::Speech, voice_engine::EngineRequest};
//!
//! let environment = voice::environment();
//! let request = EngineRequest::new(&environment.url, "", Duration::from_secs(180))?;
//! let engine = voice::connect(&request, &environment, &mut std::io::stderr())?;
//! let speech = Speech { speaker: "2".into(), speed: 1.0, say: "こんにちは".into() };
//! let wav = voice::synthesize(&engine.url, &speech)?;
//! // 使い終わったら、sdh が起動したときだけ停止する
//! if let Some(started) = &engine.started {
//!     voice::stop(started, &environment);
//! }
//! # Ok::<(), String>(())
//! ```

use std::io::Write;
use std::time::{Duration, Instant};

use crate::showcase::domain::speech::{Speech, kana_of_query};
use crate::showcase::domain::voice_engine::{CONTAINER, EngineRequest, EngineUrl, ReadyEngine, StartedEngine, VoiceEnvironment};
use crate::showcase::infrastructure::container_runtime::{Runtime, usable_runtimes};
use crate::showcase::infrastructure::engine_install::EngineFolder;
use crate::showcase::infrastructure::{mp3, voice_environment, voicevox_api};

/// 起動した VOICEVOX の応答を確認する間隔。
const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// 今の環境の値。
pub fn environment() -> VoiceEnvironment {
    voice_environment::current()
}

/// VOICEVOX に接続する。候補のどれにも接続できず、URL がこの PC なら、起動して応答を待つ。
/// 途中の状況は log に書く。
pub fn connect(request: &EngineRequest, environment: &VoiceEnvironment, log: &mut dyn Write) -> Result<ReadyEngine, String> {
    let candidates = request.candidates(&voicevox_api::has_address);
    let find = |started: Option<StartedEngine>| {
        let (url, version) = candidates.iter().find_map(|url| Some((url.clone(), voicevox_api::version(url)?)))?;
        Some(ReadyEngine { version, url, started })
    };
    if let Some(ready) = find(None) {
        return Ok(ready);
    }
    let url = &request.url;
    if !url.is_this_pc() {
        return Err(format!("VOICEVOX に接続できません（{url}）。この PC の外なので、起動できません。{url} の VOICEVOX を起動してください"));
    }
    let tried = candidates.iter().map(EngineUrl::to_string).collect::<Vec<_>>().join("・");
    let started = start(request, environment, &tried, log)?;
    let begin = Instant::now();
    while begin.elapsed() < request.wait {
        if let Some(ready) = find(Some(started.clone())) {
            let _ = writeln!(log, "起動しました");
            return Ok(ready);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    // 応答しないものを残さない
    let what = match &started {
        StartedEngine::Local => {
            stop(&started, environment);
            "この PC に入れた VOICEVOX ENGINE".to_string()
        }
        StartedEngine::Container(runtime) => {
            Runtime::new(runtime, environment).remove();
            format!("{runtime} の {CONTAINER}")
        }
    };
    let seconds = request.wait.as_secs();
    Err(format!("VOICEVOX を起動しましたが、{seconds} 秒待っても応答がありません（{tried}）。起動したもの（{what}）は止めました"))
}

/// 使える実行環境を順に試し、どれでも起動できなければ、この PC に入れて起動する。応答は待たない。
/// 実行環境が指定されているときは、それだけを試し、指定どおりにできなかった理由を返す。
fn start(request: &EngineRequest, environment: &VoiceEnvironment, tried: &str, log: &mut dyn Write) -> Result<StartedEngine, String> {
    let runtimes = usable_runtimes(&request.runtime, environment);
    let _ = writeln!(log, "VOICEVOX に接続できないので（{tried}）、起動します");
    let mut errors = vec![];
    if runtimes.is_empty() {
        errors.push("起動に使える podman・docker・nerdctl がありません（入っていないか、動いていない）".to_string());
    }
    for runtime in runtimes {
        match Runtime::new(&runtime, environment).start(request.url.port, log) {
            Ok(()) => return Ok(StartedEngine::Container(runtime)),
            Err(e) => {
                let _ = writeln!(log, "エラー：{e}");
                errors.push(e);
            }
        }
    }
    if request.runtime.is_empty() {
        let _ = writeln!(log, "コンテナで起動できないので、VOICEVOX ENGINE をこの PC に入れて動かします");
        match install_and_start(&request.url, environment, log) {
            Ok(()) => return Ok(StartedEngine::Local),
            Err(e) => {
                let _ = writeln!(log, "エラー：{e}");
                errors.push(e);
            }
        }
    }
    Err(format!("VOICEVOX を起動できません（{}）", errors.join("／")))
}

fn install_and_start(url: &EngineUrl, environment: &VoiceEnvironment, log: &mut dyn Write) -> Result<(), String> {
    let folder = EngineFolder::of(environment).ok_or("VOICEVOX を入れる場所（ホームのフォルダー）が分かりません")?;
    let program = folder.install(log)?;
    folder.start(&program, url)
}

/// sdh が起動した VOICEVOX を停止する。停止したら真。
pub fn stop(started: &StartedEngine, environment: &VoiceEnvironment) -> bool {
    match started {
        StartedEngine::Container(runtime) => Runtime::new(runtime, environment).stop(),
        StartedEngine::Local => EngineFolder::of(environment).is_some_and(|folder| folder.stop()),
    }
}

/// 前の sdh が起動したまま残っている VOICEVOX を停止する（`sdh explain --stop`）。1 つでも停止したら真。
/// runtime（`--runtime` の値）が空なら、この PC に入れたものと、使えるすべての実行環境のコンテナを停止する。
pub fn stop_remaining(runtime: &str, environment: &VoiceEnvironment) -> bool {
    if !runtime.is_empty() {
        return stop(&StartedEngine::of_runtime(runtime), environment);
    }
    let local = stop(&StartedEngine::Local, environment);
    let containers = usable_runtimes("", environment).into_iter().map(StartedEngine::Container);
    containers.fold(local, |stopped, container| stop(&container, environment) || stopped)
}

/// 文を音声（WAV）にする。声の調子は VOICEVOX の既定のまま、速さと周波数だけを変える。
pub fn synthesize(url: &EngineUrl, speech: &Speech) -> Result<Vec<u8>, String> {
    let text = speech.request_text();
    let query = voicevox_api::audio_query(url, &speech.speaker, &text).map_err(|e| format!("読みを作れません：{text}（{e}）"))?;
    let query = speech.adjust_query(&query);
    voicevox_api::synthesis(url, &speech.speaker, &query).map_err(|e| format!("音声を作れません：{text}（{e}）"))
}

/// 文を音声（MP3）にする。
pub fn synthesize_mp3(url: &EngineUrl, speech: &Speech) -> Result<Vec<u8>, String> {
    let wav = synthesize(url, speech)?;
    wav_to_mp3(&wav).map_err(|e| format!("MP3 にできません：{}（{e}）", speech.say))
}

/// WAV を MP3 にする。
pub fn wav_to_mp3(wav: &[u8]) -> Result<Vec<u8>, String> {
    mp3::from_wav(wav)
}

/// 文の読み（カナ）を調べる。say を、空白を除かずにそのまま渡す。
pub fn kana(url: &EngineUrl, speaker: &str, say: &str) -> Result<String, String> {
    voicevox_api::audio_query(url, speaker, say).map(|query| kana_of_query(&query))
}
