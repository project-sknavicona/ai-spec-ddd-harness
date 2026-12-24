//! sdh explain --stop：前の sdh が起動したまま残っている VOICEVOX を停止する。

use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

use sdh::showcase::domain::voice_engine::ENGINE_VERSION;

use super::running::*;
use crate::support::Workspace;

const STOPPED: &str = "停止しました：sdh-voicevox";
const NOT_RUNNING: &str = "sdh コマンドが起動したコンテナ（sdh-voicevox）は動いていません";

#[test]
fn ac_0019_47_only_own_container_is_stopped() {
    let (w, own) = (whole(), Workspace::empty());
    // 動いているコンテナを、名前のファイルで表す
    own.write("sdh-voicevox", "").write("voicevox-of-someone", "");
    let folder = own.path().display();
    let tools = only_git().with("podman", &format!("case \"$1\" in stop) rm '{folder}'/\"$2\" 2>/dev/null;; esac"));
    let [first, second] = [(); 2].map(|()| explain_with(&w.0, &tools, &["--stop"]));
    assert!(first.stderr.contains(STOPPED) && second.stderr.contains(NOT_RUNNING));
    assert_eq!((first.code, second.code), (0, 0));
    println!("実際: 動いているコンテナ={:?}", own.files());
    assert_eq!(own.files(), ["voicevox-of-someone"]);
    assert!(calls(&tools).iter().all(|call| !call.contains("someone")));
}

#[test]
fn ac_0019_64_nothing_to_stop() {
    let out = explain(&Workspace::empty(), &["--stop", "--url", "https://x"]);
    assert!(out.stderr.contains(NOT_RUNNING));
    assert_eq!(out.code, 0);
}

#[test]
fn ac_0019_65_local_engine_is_stopped() {
    let tools = only_git();
    // 起動した VOICEVOX ENGINE の代わり。停止を頼まれなくても、30 秒で終わる
    let mut engine = Command::new("sleep").arg("30").stdin(Stdio::null()).spawn().unwrap();
    let pid_file = tools.environment().data_dir.unwrap().join(format!("sdh/voicevox/{ENGINE_VERSION}/sdh-voicevox.pid"));
    std::fs::create_dir_all(pid_file.parent().unwrap()).unwrap();
    std::fs::write(&pid_file, engine.id().to_string()).unwrap();
    let out = explain_with(&whole().0, &tools, &["--stop"]);
    if pid_file.exists() {
        let _ = engine.kill();
    }
    let ended = engine.wait().unwrap();
    println!("実際: プロセスの終わり方={ended}、番号のファイルがあるか={}", pid_file.exists());
    assert_eq!(ended.signal(), Some(15));
    assert!(!pid_file.exists());
    assert!(out.stderr.contains(STOPPED));
    assert_eq!(out.code, 0);
}
