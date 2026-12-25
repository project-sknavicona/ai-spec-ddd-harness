//! デモの例の案件。ストーリー STORY-0001・STORY-0002 と変更要求 CHG-0001 がある。

use sdh::showcase::domain::voice_engine::VoiceEnvironment;
use sdh::showcase::presentation::demo::demo;
use sdh::specification::application::load::{LoadedSpec, load};

use super::super::support::spec_project::SpecProject;
use super::super::support::{Output, Workspace, strings};

pub const PRODUCT: &str = "demo/product.yaml";
pub const STORY: &str = "demo/story-STORY-0001.yaml";
pub const INITIAL: &str = "demo/story-STORY-0001-initial.yaml";
/// 正しいスライド 1 枚。
pub const SCENE: &str = "scenes:\n  - title: 一覧\n    narration: 一覧を開く。\n";

/// STORY-0001 の章。スライドに story か from があるときに要る。
pub const CHAPTER: &str = "chapters:\n  - { story: STORY-0001, title: 期限の章, narration: 期限の話。 }\n";
/// ストーリーのデモの 1 枚目を使う、製品のスライド。
pub const FROM_STORY: &str = "scenes:\n  - from: { story: STORY-0001, scene: 1 }\n";

/// 案件を作る。
pub fn project() -> Workspace {
    let story = |id: &str, title: &str| format!("format: sdh/story@1\nid: {id}\ntitle: {title}\nas: 司書\nwant: 期限を知る\nbecause: 督促のため\n");
    SpecProject::new()
        .with("spec/stories/STORY-0001.yaml", &story("STORY-0001", "期限を知りたい"))
        .with("spec/stories/STORY-0002.yaml", &story("STORY-0002", "督促を送りたい"))
        .with("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nstory: STORY-0001\n")
        .on_disk()
}

/// 台本。head は種類などの行、rest は scenes などの行（どちらも改行で終わる）。
pub fn script(head: &str, rest: &str) -> String {
    format!("format: sdh/demo@1\n{head}title: 貸出\n{rest}")
}

pub fn product(rest: &str) -> String {
    script("kind: product\n", rest)
}

pub fn story(rest: &str) -> String {
    script("kind: story\nstory: STORY-0001\n", rest)
}

/// 1 枚のスライドに、narration だけを書いた製品の台本。
pub fn narrated(narration: &str) -> String {
    product(&format!("scenes:\n  - title: 一覧\n    narration: \"{narration}\"\n"))
}

/// sdh demo を実行する。環境の値は決めたものを使い、結果を「実際:」の行に出す。
pub fn run_with(w: &Workspace, environment: &VoiceEnvironment, args: &[&str]) -> Output {
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let all = strings(&[&["--root", w.path().to_str().unwrap()], args].concat());
    let code = demo(&all, environment, &mut stdout, &mut stderr);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    let out = Output { code, stdout: text(stdout), stderr: text(stderr) };
    println!("実際: sdh demo {args:?} の終了コード={}\n実際: 標準出力={}\n実際: 標準エラー={}", out.code, out.stdout, out.stderr);
    out
}

/// 音声を使わずに sdh demo を実行する。
pub fn run(w: &Workspace, args: &[&str]) -> Output {
    assert!(args.contains(&"--no-voice"), "音声を使うテストは、まねるサーバーを用意する");
    run_with(w, &VoiceEnvironment::default(), args)
}

/// 台本 1 つを path に置いて HTML を作る。
pub fn build(path: &str, content: &str) -> (Workspace, Output) {
    let w = project();
    w.write(path, content);
    let out = run(&w, &["--no-voice", path]);
    (w, out)
}

/// 台本を受け付けて、HTML ができることを確かめる。HTML を返す。
pub fn accepted(path: &str, content: &str) -> String {
    let (w, out) = build(path, content);
    assert_eq!((out.code, out.stdout.contains("[エラー]")), (0, false), "{content}");
    w.read(&html(path))
}

/// 台本を拒否し、HTML ができないことを確かめる。エラーの行を返す。
pub fn refused(path: &str, content: &str) -> String {
    let (w, out) = build(path, content);
    let made = has(&w, &html(path));
    println!("実際: HTML ができたか={made}");
    assert!(out.code == 1 && out.stdout.contains(&format!("[エラー] {path}：")) && !made, "{content}");
    out.stdout
}

/// 台本の HTML のパス。
pub fn html(script: &str) -> String {
    script.replace(".yaml", ".html")
}

pub fn has(w: &Workspace, path: &str) -> bool {
    w.join(path).exists()
}

/// デモに関わるファイルの一覧と内容。
pub fn demo_files(w: &Workspace) -> Vec<(String, Vec<u8>)> {
    let in_demo = w.files().into_iter().filter(|path| path.starts_with("demo/"));
    in_demo.map(|path| (path.clone(), std::fs::read(w.join(&path)).unwrap())).collect()
}

pub fn loaded(w: &Workspace) -> LoadedSpec {
    load(w.path()).unwrap()
}

/// 開始タグの一覧（`<` から `>` まで）。
pub fn tags<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let start = format!("<{name}");
    let found = html.match_indices(&start).map(|(at, _)| &html[at..at + html[at..].find('>').unwrap() + 1]);
    found.filter(|tag| tag[start.len()..].starts_with([' ', '>'])).collect()
}
