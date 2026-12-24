//! セリフの分け方・長さ・強調の指定。

use sdh::showcase::domain::demo_line::spoken_ms;
use sdh::showcase::domain::demo_script::DemoScript;
use sdh::showcase::domain::demo_source::parse;

use super::project::*;

fn parsed(content: &str) -> DemoScript {
    parse(PRODUCT, content.as_bytes()).unwrap()
}

#[test]
fn ac_0020_08_split() {
    let page = accepted(PRODUCT, &narrated("一覧を開く。（期限。延滞）を見る。"));
    // セリフは、スライドの data-lines 属性に JSON で入る
    let slide = *tags(&page, "section").iter().rfind(|tag| tag.contains("data-lines")).unwrap();
    let texts: Vec<&str> = slide.split("&quot;t&quot;:&quot;").skip(1).map(|rest| rest.split("&quot;").next().unwrap()).collect();
    println!("実際: セリフ={texts:?}");
    assert_eq!(texts, ["一覧を開く。", "（期限。延滞）を見る。"]);
}

#[test]
fn ac_0020_09_length() {
    accepted(PRODUCT, &narrated(&"あ".repeat(90)));
    let error = refused(PRODUCT, &narrated(&"あ".repeat(91)));
    assert!(error.contains("91 字あります"));
    let long = format!("scenes:\n  - title: 一覧\n    narration: {}\n", "あ".repeat(91));
    accepted(INITIAL, &script("kind: story\nstory: STORY-0001\nedition: initial\n", &long));
}

#[test]
fn ac_0020_10_seconds() {
    let content = narrated(&"あ".repeat(50));
    for (seconds, slide_ms) in [("", 7850), ("    seconds: 9\n", 9000)] {
        let mut script = parsed(&format!("{content}{seconds}"));
        let total = script.seconds();
        // 表紙だけの長さ（M ミリ秒）は、表紙のセリフから計算する
        let cover: i64 = script.slides()[0].lines.iter().map(|line| (line.text.chars().count() as i64 * 150).max(1200) + 350).sum();
        let slides = script.slides();
        assert_eq!(slides.len(), 2);
        let got = spoken_ms(&slides[1].lines) + slides[1].extra_ms;
        println!("実際: デモの長さ={total} 秒（ほかのページ {cover} ミリ秒、スライド {got} ミリ秒）");
        assert_eq!(got, slide_ms);
        assert_eq!(total, (cover + slide_ms + 999) / 1000);
        script.scenes.clear();
        assert_eq!(script.seconds(), (cover + 999) / 1000);
    }
}

fn focused(screen: &str, focus: &str) -> String {
    product(&format!("scenes:\n  - title: 一覧\n{screen}    lines:\n      - {{ text: 一覧を開く。, focus: \"{focus}\" }}\n"))
}

/// 画像のある案件で台本を確かめ、受け付けたかを返す。
fn accepts(content: &str) -> bool {
    let w = project();
    w.write("demo/assets/a.png", "PNG").write(PRODUCT, content);
    let out = run(&w, &["--no-voice"]);
    assert_eq!(out.stdout.contains("[エラー]"), out.code == 1);
    assert_eq!(has(&w, "demo/product.html"), out.code == 0);
    out.code == 0
}

const IMAGE: &str = "    screen: { kind: image, src: assets/a.png }\n";

#[test]
fn ac_0020_11_focus() {
    let terminal = "    screen: { kind: terminal, body: \"1\\n2\\n3\" }\n";
    let html = "    screen: { kind: html, body: '<p data-k=\"a\">x</p>' }\n";
    let cases = [
        (terminal, "2-3", true),
        (terminal, "4", false),
        (html, "a", true),
        (html, "b", false),
        (IMAGE, "10,10,50,50", true),
        (IMAGE, "60,10,50,50", false),
        ("", "a", false),
    ];
    for (screen, focus, want) in cases {
        assert_eq!(accepts(&focused(screen, focus)), want, "{screen}{focus}");
    }
}

#[test]
fn ac_0020_12_exclusive() {
    refused(PRODUCT, &product(&format!("{SCENE}    lines: [{{ text: 期限を見る。 }}]\n")));
    refused(PRODUCT, &product(&format!("{SCENE}    mood: happy\n")));
    for mood in ["normal", "bright", "strong", "gentle", "serious", "worried"] {
        accepted(PRODUCT, &product(&format!("{SCENE}    mood: {mood}\n")));
    }
}

#[test]
fn ac_0020_48_focus_edge() {
    assert!(accepts(&focused(IMAGE, "50,50,50.5,50.5")));
    assert!(!accepts(&focused(IMAGE, "50,50,50.6,50")));
}

#[test]
fn ac_0020_57_chapter_length() {
    let chapter = |chars: usize| {
        let narration = "あ".repeat(chars);
        product(&format!("{}{SCENE}    story: STORY-0001\n", CHAPTER.replace("期限の話。", &narration)))
    };
    accepted(PRODUCT, &chapter(90));
    assert!(refused(PRODUCT, &chapter(91)).contains("章 1 のセリフ 1：91 字あります"));
}
