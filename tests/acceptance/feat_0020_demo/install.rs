//! コンテナの実行環境が無いときに、公式の VOICEVOX ENGINE をこの PC に入れて使う。

use super::super::support::{Output, Workspace};
use super::project::*;
use super::tools::{FakeTools, engine_program, seven_zip};
use super::voicevox::{Behavior, FakeVoicevox};

const FOLDER: &str = "data/sdh/voicevox/0.26.1";

/// まねる VOICEVOX ENGINE が動いている間だけ応答するサーバーを用意して、sdh demo を実行する。
fn run_installing(w: &Workspace, tools: &FakeTools) -> Output {
    let server = FakeVoicevox::start(Behavior { while_exists: Some(tools.running()), ..Default::default() });
    run_with(w, &tools.environment(), &["--url", &server.url(), PRODUCT])
}

#[test]
fn ac_0020_42_install_once() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let tools = FakeTools::none().curl();
    let archive = seven_zip(&[("linux/run", engine_program(&tools).as_bytes()), ("linux/readme.txt", b"x")]);
    // 2 つに分けた配布物を、つないで展開する
    let (first, second) = archive.split_at(100);
    let tools = tools.release(&[("engine.7z.001", first), ("engine.7z.002", second)]);

    let out = run_installing(&w, &tools);
    let files = tools.data_files();
    assert_eq!(out.code, 0);
    for name in [".sdh-installed", "linux/run", "linux/readme.txt"] {
        assert!(files.contains(&format!("{FOLDER}/{name}")), "{name}");
    }
    let downloads = tools.calls();
    assert_eq!(downloads.len(), 3, "一覧と、分割ファイル 2 つ");

    // sdh は、止めるよう頼むだけで終わりを待たない。止まりかけのものに、次の実行が接続しないように待つ
    tools.wait_until_stopped();
    w.write(PRODUCT, narrated("別の文。"));
    let out = run_installing(&w, &tools);
    assert_eq!((out.code, tools.calls()), (0, downloads));
}

#[test]
fn ac_0020_43_unsafe_name() {
    for name in ["../a.7z.001", "/a.7z.001", "a\\b.7z.001"] {
        let w = project();
        w.write(PRODUCT, product(SCENE));
        let tools = FakeTools::none().curl().release(&[(name, b"x")]);
        let out = run_installing(&w, &tools);
        assert!(out.stdout.contains("分割ファイルの一覧が読めません") && out.code == 1);
        let files = tools.data_files();
        assert!(files.iter().all(|path| path.starts_with(FOLDER)) && !files.contains(&format!("{FOLDER}/.sdh-installed")));
        assert!(!tools.all_files().iter().any(|path| path.ends_with("a.7z.001") || path.ends_with("b.7z.001")));
        let at_root = std::path::Path::new("/a.7z.001").exists();
        println!("実際: {name} のとき /a.7z.001 があるか={at_root}");
        assert!(!at_root);
    }
}

#[test]
fn ac_0020_55_escape() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let archive = seven_zip(&[("../x", b"x")]);
    let tools = FakeTools::none().curl().release(&[("engine.7z.001", &archive)]);
    let out = run_installing(&w, &tools);
    let files = tools.data_files();
    let escaped = tools.all_files().iter().any(|path| path.ends_with("/x"));
    println!("実際: x があるか={escaped}");
    assert!(out.stdout.contains("を展開できません") && out.stdout.contains("../x") && out.code == 1);
    assert!(!escaped && !files.contains(&format!("{FOLDER}/.sdh-installed")));
}
