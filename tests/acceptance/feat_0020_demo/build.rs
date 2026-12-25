//! HTML の作成と、台本との一致の確認（--check）、言い換えの候補。

use super::project::*;

const HTML_SCREEN: &str = "    screen: { kind: html, body: '<p data-k=\"a\">画面</p>' }\n";

#[test]
fn ac_0020_17_output() {
    let w = project();
    w.write(STORY, story(&format!("{SCENE}{HTML_SCREEN}")));
    let html = "demo/story-STORY-0001.html";
    let first = run(&w, &["--no-voice", STORY]);
    let page = w.read(html);
    let second = run(&w, &["--no-voice", STORY]);
    let mark = "<meta name=\"sdh-demo-digest\" content=\"";
    let digest = page.split_once(mark).unwrap().1.split('"').next().unwrap();
    let frames = tags(&page, "iframe");
    println!("実際: ハッシュ値={digest}\n実際: iframe={frames:?}\n実際: 司書があるか={}", page.contains("司書"));
    assert!(digest.len() == 16 && digest.chars().all(|c| c.is_ascii_hexdigit()));
    assert!(!frames.is_empty() && frames.iter().all(|tag| tag.contains("sandbox=\"") && !tag.contains("allow-scripts")));
    assert!(!page.contains("司書"));
    assert!(page == w.read(html), "2 回目の HTML が違う");
    assert_eq!((first.code, second.code), (0, 0));
}

#[test]
fn ac_0020_18_self_contained() {
    use sdh::showcase::domain::demo_place::audio_file;
    let w = project();
    w.write(PRODUCT, product(&format!("{SCENE}    screen: {{ kind: image, src: assets/a.png }}\n"))).write("demo/assets/a.png", "PNG");
    let script = sdh::showcase::domain::demo_source::load_script(&loaded(&w).files(), PRODUCT).unwrap().script;
    for speech in script.speeches() {
        w.write(&audio_file(PRODUCT, &speech), "MP3");
    }
    assert_eq!(run(&w, &["--no-voice"]).code, 0);
    let page = w.read("demo/product.html");
    let links: Vec<&str> = [" src=\"", " href=\"", " src='", " href='"]
        .iter()
        .flat_map(|key| page.split(key).skip(1).map(|rest| rest.split(['"', '\'']).next().unwrap()))
        .collect();
    println!("実際: src と href={links:?}");
    assert!(links.contains(&"assets/a.png") && page.contains("audio/product/"));
    assert!(links.iter().all(|link| !link.starts_with("http://") && !link.starts_with("https://")));
}

#[test]
fn ac_0020_19_check_states() {
    let w = project();
    w.write(STORY, story(SCENE)).write(PRODUCT, product(&format!("{CHAPTER}{FROM_STORY}")));
    let check = |want: (&str, i32)| {
        let before = demo_files(&w);
        let out = run(&w, &["--check", "--no-voice", PRODUCT]);
        assert!(out.stdout.contains(want.0) && out.code == want.1, "{want:?}");
        assert!(demo_files(&w) == before, "demo/ が変わった");
    };
    check(("[無い]", 1));
    run(&w, &["--no-voice", PRODUCT]);
    check(("問題ありません", 0));
    let original = w.read(PRODUCT);
    w.write(PRODUCT, format!("{original}summary: 変えた\n"));
    check(("[古い]", 1));
    w.write(PRODUCT, original).write(STORY, story(&SCENE.replace("一覧を開く", "一覧を見る")));
    check(("[古い]", 1));
}

#[test]
fn ac_0020_20_check_audio() {
    let w = project();
    w.write(PRODUCT, narrated("一つ目。二つ目。"));
    run(&w, &["--no-voice"]);
    // --check は VOICEVOX に接続しない
    let with_audio = run_with(&w, &Default::default(), &["--check"]);
    // 表紙の 1 件と、スライドの 2 件
    assert!(with_audio.stdout.contains("[音声が無い] demo/product.yaml の音声が 3 件ありません"));
    let without = run(&w, &["--check", "--no-voice"]);
    assert_eq!((with_audio.code, without.code), (1, 0));
}

/// 8 行目に「写した」がある台本。
fn wording_script() -> String {
    let content = product("summary: 貸出の説明\nabout: 貸出\nscenes:\n  - title: 一覧\n    narration: 一覧を写した。\n");
    assert!(content.lines().nth(7).unwrap().contains("写した"));
    content
}

#[test]
fn ac_0020_21_check_wording() {
    let w = project();
    let initial = "kind: story\nstory: STORY-0001\nedition: initial\n";
    w.write(PRODUCT, wording_script()).write(INITIAL, script(initial, "scenes:\n  - { title: 一覧, narration: 写した。 }\n"));
    run(&w, &["--no-voice"]);
    let out = run(&w, &["--check", "--no-voice"]);
    let lines: Vec<&str> = out.stdout.lines().filter(|line| line.starts_with("[言い換え]")).collect();
    assert!(lines.len() == 1 && lines[0].starts_with("[言い換え] demo/product.yaml:8: 「写し」→"), "{lines:?}");
    assert_eq!(out.code, 0);
}

#[test]
fn ac_0020_22_check_wording_many() {
    let w = project();
    w.write(PRODUCT, narrated(&"写した。".repeat(23)));
    run(&w, &["--no-voice"]);
    let out = run(&w, &["--check", "--no-voice"]);
    let shown = out.stdout.lines().filter(|line| line.starts_with("[言い換え] demo/product.yaml:")).count();
    println!("実際: 候補の数={shown}");
    assert!(shown == 20 && out.stdout.contains("[言い換え] ほか 3 か所") && out.code == 0);
}

#[test]
fn ac_0020_49_build_wording() {
    let w = project();
    w.write(PRODUCT, wording_script());
    let out = run(&w, &["--no-voice", PRODUCT]);
    assert!(out.code == 0 && out.stdout.lines().any(|line| line.starts_with("[言い換え] demo/product.yaml:8:")));
    assert!(has(&w, "demo/product.html"));

    w.remove("demo/product.html");
    w.write(".sdh/wording.yaml", "{");
    let out = run(&w, &["--no-voice", PRODUCT]);
    assert!(out.code == 0 && has(&w, "demo/product.html"));
    assert!(!format!("{}{}", out.stdout, out.stderr).contains("言い換え") && !out.stdout.contains("wording"));
}

#[test]
fn ac_0020_45_credit_is_hidden_on_narrow_screens() {
    let w = project();
    w.write(PRODUCT, product(SCENE));
    assert_eq!(run(&w, &["--no-voice", PRODUCT]).code, 0);
    let html = w.read("demo/product.html");
    let element = html.lines().find(|line| line.contains("class=\"credit\"")).unwrap();
    let rules: Vec<&str> = html.lines().filter(|line| line.contains(".credit{")).collect();
    println!("実際: 要素={element:?} CSS={rules:?}");
    assert!(element.contains("<span class=\"credit\">音声：VOICEVOX:四国めたん</span>"));
    assert_eq!(rules.len(), 2);
    assert!(!rules[0].starts_with("@media") && !["display:none", "visibility:hidden", "opacity:0"].iter().any(|hide| rules[0].contains(hide)));
    assert_eq!(rules[1], "@media (max-width:760px){.credit{display:none}}");
    // 親の nav.controls とクレジットの要素を隠す指定は無い
    let parent = html.lines().find(|line| line.contains("<nav class=\"controls\"")).unwrap();
    assert!(!parent.contains("hidden") && !element.contains(" hidden"));
    let hides = |rule: &str| rule.starts_with(".controls{") && ["display:none", "visibility:hidden", "opacity:0"].iter().any(|hide| rule.contains(hide));
    assert!(!html.split('}').any(|rule| hides(rule.trim_start())));
}
