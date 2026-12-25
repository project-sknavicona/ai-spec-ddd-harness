//! 製品のデモの章と、ストーリーのデモのスライドを使う指定。

use sdh::showcase::domain::demo_slides::Page;
use sdh::showcase::domain::demo_source::parse;

use super::project::*;

const CHAPTERS: &str = "chapters:\n  - { story: STORY-0001, title: 期限の章, narration: 期限の話。 }\n  - { story: STORY-0002, title: 督促の章, narration: 督促の話。 }\n";

fn scenes(stories: &[&str]) -> String {
    let scene = |(n, story): (usize, &&str)| {
        let story = if story.is_empty() { String::new() } else { format!(", story: {story}") };
        format!("  - {{ title: 場面{n}, narration: 説明。{story} }}\n")
    };
    format!("scenes:\n{}", stories.iter().enumerate().map(scene).collect::<String>())
}

#[test]
fn ac_0020_13_toc() {
    let content = product(&format!("{CHAPTERS}{}", scenes(&["", "STORY-0001", "STORY-0002", ""])));
    let html = accepted(PRODUCT, &content);
    let script = parse(PRODUCT, content.as_bytes()).unwrap();
    let pages: Vec<String> = script
        .slides()
        .iter()
        .map(|slide| match &slide.page {
            Page::Cover => "表紙".to_string(),
            Page::Contents => "目次".to_string(),
            Page::ChapterStart { chapter, .. } => chapter.title.clone(),
            Page::Scene { scene, .. } => scene.title.clone(),
        })
        .collect();
    let items: Vec<String> = script.contents().into_iter().map(|item| item.label).collect();
    println!("実際: ページの順={pages:?}\n実際: 目次={items:?}");
    assert_eq!(pages, ["表紙", "目次", "場面0", "期限の章", "場面1", "督促の章", "場面2", "場面3"]);
    assert_eq!(items, ["はじめに", "第 1 章", "第 2 章", "最後に"]);
    // HTML のページの順。ページの中身は section 要素に入る
    let sections: Vec<&str> = html.split("<section class=\"slide").skip(1).collect();
    assert_eq!(sections.len(), pages.len());
    for (section, title) in sections.iter().zip(&pages).skip(2) {
        assert!(section.contains(title.as_str()), "{title}: {section}");
    }
    let places: Vec<usize> = items.iter().map(|item| sections[1].find(&format!(">{item}<")).expect("目次の項目")).collect();
    assert!(places.is_sorted(), "{places:?}");
}

#[test]
fn ac_0020_14_mismatch() {
    refused(PRODUCT, &product(&format!("{CHAPTERS}{}", scenes(&["STORY-0001"]))));
    refused(PRODUCT, &product(&format!("{CHAPTER}{}", scenes(&["STORY-0001", "STORY-0002"]))));
    let error = refused(PRODUCT, &product(&format!("{CHAPTERS}{}", scenes(&["STORY-0001", "STORY-0002", "STORY-0001"]))));
    assert!(error.contains("まとめて並べます"));
    refused(PRODUCT, &product(&format!("{}{}", CHAPTER.replace(", narration: 期限の話。", ""), scenes(&["STORY-0001"]))));
    refused(STORY, &story(&format!("{CHAPTER}{}", scenes(&["STORY-0001"]))));
}

const TWO_SCENES: &str = "scenes:\n  - { title: 一枚目の題, narration: 一枚目の話。 }\n  - title: 二枚目の題\n    narration: 二枚目の話。\n    screen: { kind: terminal, body: 二枚目の画面 }\n";

#[test]
fn ac_0020_15_reuse() {
    let w = project();
    w.write(STORY, story(TWO_SCENES)).write(
        PRODUCT,
        product(&format!("{CHAPTER}{}    mood: bright\n", FROM_STORY.replace("scene: 1", "scene: 2"))),
    );
    let out = run(&w, &["--no-voice", PRODUCT]);
    let page = w.read("demo/product.html");
    let shown = ["二枚目の題", "二枚目の話。", "二枚目の画面", "一枚目"].map(|text| page.contains(text));
    println!("実際: 2 枚目の題・セリフ・画面、1 枚目があるか={shown:?}");
    assert_eq!((out.code, shown), (0, [true, true, true, false]));
}

#[test]
fn ac_0020_16_refuse_from() {
    let refused_from = |path: &str, content: String| {
        let w = project();
        w.write(STORY, story(TWO_SCENES)).write(path, content);
        let out = run(&w, &["--no-voice", path]);
        assert!(out.code == 1 && out.stdout.contains("[エラー]") && !has(&w, &html(path)));
        out.stdout
    };
    let from = |story: &str, scene: i64, more: &str| format!("scenes:\n  - from: {{ story: {story}, scene: {scene} }}\n{more}");
    assert!(refused_from(PRODUCT, product(&from("STORY-0001", 3, ""))).contains("スライド 3 はありません"));
    refused_from(PRODUCT, product(&from("STORY-0002", 1, "")));
    assert!(refused_from(PRODUCT, product(&from("STORY-0001", 1, "    title: 重ねた題\n"))).contains("from と一緒に"));
    let other = "demo/story-STORY-0002.yaml";
    refused_from(other, script("kind: story\nstory: STORY-0002\n", &from("STORY-0001", 1, "")));
}
