//! VOICEVOX を探す場所と、コンテナでの起動・停止。
//!
//! 利用者の VOICEVOX に接続しないよう、既定の URL（ポート 50021）は値だけを調べ、実行するときは必ず別の URL を渡す。

use std::time::{Duration, Instant};

use sdh::showcase::domain::voice_engine::{EngineRequest, EngineUrl, VoiceEnvironment};
use sdh::showcase::infrastructure::voice_environment::from_variables;

use super::project::*;
use super::tools::FakeTools;
use super::voicevox::{Behavior, FakeVoicevox, Request};

#[test]
fn ac_0020_36_url_form() {
    let read = |url: &str| {
        let read = EngineUrl::parse(url);
        println!("実際: {url} → {read:?}");
        read.map(|url| url.port)
    };
    let accepted = ["http://127.0.0.1:50021", "http://127.0.0.1:50021/", "http://[::1]:8080/v", "http://example.invalid"];
    assert_eq!(accepted.map(read), [50021, 50021, 8080, 80].map(Ok));
    assert!(read("https://127.0.0.1").unwrap_err().contains("http:// で始めてください"));
    assert!(read("http://").is_err() && read("abc").is_err());
}

#[test]
fn ac_0020_37_candidates() {
    let environment = |variable: Option<&str>| from_variables(&|name| (name == "VOICEVOX_URL").then_some(variable?.into()));
    let candidates = |url: &str| {
        let request = EngineRequest::new(url, "", Duration::ZERO).unwrap();
        // 2 つの名前は、どちらも引けることにする
        let found: Vec<String> = request.candidates(&|_, _| true).iter().map(EngineUrl::to_string).collect();
        println!("実際: 試す URL={found:?}");
        found
    };
    let default = ["http://127.0.0.1:50021", "http://host.containers.internal:50021", "http://host.docker.internal:50021"];
    assert_eq!(candidates(&environment(None).url), default);
    assert_eq!(candidates(&environment(Some("")).url), default);
    assert_eq!(candidates(&environment(Some("http://127.0.0.1:9")).url), ["http://127.0.0.1:9"]);
    let request = EngineRequest::new("", "", Duration::ZERO).unwrap();
    assert_eq!(request.candidates(&|_, _| false).len(), 1, "名前を引けない所は試さない");

    // VOICEVOX_URL と --url の両方があるときは、--url だけに接続する
    let (by_variable, by_option) = (FakeVoicevox::start(Behavior::default()), FakeVoicevox::start(Behavior::default()));
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let environment = VoiceEnvironment { url: by_variable.url(), ..FakeTools::none().environment() };
    assert_eq!(run_with(&w, &environment, &["--url", &by_option.url()]).code, 0);
    let counts = (by_variable.take().len(), by_option.take().len());
    println!("実際: 要求の数（VOICEVOX_URL、--url）={counts:?}");
    assert!(counts.0 == 0 && counts.1 > 0);
    w.write(PRODUCT, narrated("別の文。"));
    assert_eq!(run_with(&w, &environment, &[]).code, 0);
    assert!(!by_variable.take().is_empty(), "--url が無ければ VOICEVOX_URL を使う");
}

#[test]
fn ac_0020_38_remote() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let tools = FakeTools::none().runtime("podman").runtime("docker");
    let out = run_with(&w, &tools.environment(), &["--url", "http://192.0.2.1:1", PRODUCT]);
    assert!(out.stdout.contains("この PC の外なので、起動できません") && out.code == 1);
    assert!(tools.calls().is_empty());
}

#[test]
fn ac_0020_39_runtime() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let tools = FakeTools::none().broken_runtime("podman").runtime("docker");
    // 起動の指定だけを調べるので、応答は待たない
    run_with(&w, &tools.environment(), &["--url", "http://127.0.0.1:50099", "--wait", "0", PRODUCT]);
    let calls = tools.calls();
    let image = "voicevox/voicevox_engine:cpu-0.26.1";
    let run = format!("docker run -d --rm --name sdh-voicevox -p 127.0.0.1:50099:50021 {image}");
    assert!(calls.contains(&run) && calls.contains(&format!("docker image inspect {image}")));
    assert!(!calls.iter().any(|call| call.contains("pull")));
}

#[test]
fn ac_0020_40_runtime_fixed() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let tools = FakeTools::none().runtime("docker").curl();
    let dead = FakeVoicevox::start(Behavior::default()).url();
    let out = run_with(&w, &tools.environment(), &["--url", &dead, "--runtime", "nerdctl", PRODUCT]);
    assert!(tools.calls().is_empty() && tools.data_files().is_empty());
    assert!(out.stdout.contains("nerdctl を実行できません") && out.code == 1);
}

#[test]
fn ac_0020_41_wait() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let tools = FakeTools::none().runtime("docker");
    let dead = FakeVoicevox::start(Behavior::default()).url();
    let start = Instant::now();
    let out = run_with(&w, &tools.environment(), &["--url", &dead, "--wait", "2", PRODUCT]);
    let elapsed = start.elapsed();
    println!("実際: かかった時間={elapsed:?}、コンテナが残っているか={}", tools.running().exists());
    assert!(elapsed >= Duration::from_secs(2) && elapsed < Duration::from_secs(30));
    let calls = tools.calls();
    assert!(calls.iter().any(|call| call.starts_with("docker run ")) && !tools.running().exists());
    assert!(out.stdout.contains("2 秒待っても応答がありません") && out.code == 1);
}

#[test]
fn ac_0020_44_stop_own() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let tools = FakeTools::none().runtime("docker");
    let own = FakeVoicevox::start(Behavior { while_exists: Some(tools.running()), ..Default::default() });
    let out = run_with(&w, &tools.environment(), &["--url", &own.url(), PRODUCT]);
    println!("実際: sdh が起動した VOICEVOX が動いているか={}", tools.running().exists());
    assert!(out.code == 0 && own.take().iter().any(|r| matches!(r, Request::Synthesis { .. })));
    assert!(tools.calls().contains(&"docker stop sdh-voicevox".to_string()) && !tools.running().exists());

    // 人が起動したものには接続するだけで、停止のコマンドを実行しない
    let tools = FakeTools::none().runtime("docker");
    let others = FakeVoicevox::start(Behavior::default());
    w.write(PRODUCT, narrated("別の文。"));
    let out = run_with(&w, &tools.environment(), &["--url", &others.url(), PRODUCT]);
    assert!(out.code == 0 && tools.calls().is_empty());
    let version = sdh::showcase::infrastructure::voicevox_api::version(&EngineUrl::parse(&others.url()).unwrap());
    println!("実際: 人が起動した VOICEVOX の応答={version:?}");
    assert_eq!(version.as_deref(), Some("0.26.1"));
}
