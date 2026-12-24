//! デモの HTML を作る。同じ台本と同じ音声からは、いつもバイト単位で同じ HTML になる。
//!
//! 部品は、このフォルダーの page.html（枠組み）・page.css（見た目）・player.js（再生の操作）。すべてを 1 つの HTML に入れるので、
//! 画像と音声のほかには、読み込むファイルが無い。

use std::collections::BTreeMap;

use super::demo_line::{Line, sentences};
use super::demo_script::{DemoScript, Scene, Screen};
use super::demo_slides::{ContentsItem, Page, Slide};
use super::shown_date::japanese_date;
use super::speech::Speech;

const PAGE: &str = include_str!("page.html");
// 幅 760px 以下ではクレジットが隠れる。0.9.19 と同じ動き。直すかは人に確認中（spec/detail/FEAT-0024-COMPAT.md の「0.9.19 と違う動き」）
const STYLE: &str = include_str!("page.css");
const PLAYER: &str = include_str!("player.js");

/// 画面の HTML（iframe の中）に足す見た目。強調する場所に枠を付け、ほかの data-k を薄くする。
const FOCUS_STYLE: &str = "[data-k]{transition:opacity .25s,box-shadow .25s}.sdh-dim [data-k]{opacity:.45}.sdh-dim [data-k].sdh-f,.sdh-dim [data-k].sdh-f [data-k],.sdh-dim [data-k].sdh-p{opacity:1}[data-k].sdh-f{box-shadow:0 0 0 3px #e08a00;border-radius:8px}";

/// 台本のほかに、HTML に要るもの。
pub struct PageContext<'a> {
    /// 台本のハッシュ値
    pub digest: &'a str,
    /// ストーリーの ID と題
    pub story_titles: &'a BTreeMap<String, String>,
    /// 読み上げる文の音声への相対パス。音声が無ければ None（字幕だけで進む）
    pub audio_link: &'a dyn Fn(&Speech) -> Option<String>,
}

/// デモの HTML を作る。
pub fn render(script: &DemoScript, context: &PageContext) -> String {
    let slides = script.slides();
    let contents = script.contents();
    let sections: String = slides.iter().map(|slide| section(script, slide, &contents, context)).collect();
    // 台本の文は {{ }} を含むことがあるので、量の多いスライドは最後に入れる
    PAGE.replace("{{STYLE}}", STYLE.trim_end())
        .replace("{{PLAYER}}", PLAYER)
        .replace("{{TITLE}}", &escape(&script.title))
        .replace("{{DIGEST}}", context.digest)
        .replace("{{CREDIT}}", &escape(&script.effective_voice().credit))
        .replace("{{COUNT}}", &slides.len().to_string())
        .replace("{{SLIDES}}", &sections)
}

fn section(script: &DemoScript, slide: &Slide, contents: &[ContentsItem], context: &PageContext) -> String {
    let (class, inner) = match slide.page {
        Page::Cover => (" title-slide", cover(script)),
        Page::Contents => (" toc-slide", contents_page(contents)),
        Page::ChapterStart { number, chapter } => {
            let story = context.story_titles.get(&chapter.story).filter(|title| !title.is_empty()).unwrap_or(&chapter.story);
            let inner = format!(
                "<p class=\"kind\">第 {number} 章</p><h1>{}</h1><p class=\"more\">要望：{}　<a href=\"{}\">この要望の紹介を詳しく見る →</a></p>",
                escape(&chapter.title),
                escape(story),
                escape(&format!("story-{}.html", chapter.story))
            );
            (" chapter-slide", inner)
        }
        Page::Scene { number, scene, part } => {
            let part = part.map(|part| format!("<span class=\"chap\">{}</span>", part.label())).unwrap_or_default();
            let header = format!("<header><span class=\"no\">{number}</span>{part}<h2>{}</h2></header>", escape(&scene.title));
            ("", format!("{header}<div class=\"body\">{}{}</div>", screens(scene), points(&scene.points)))
        }
    };
    format!("<section class=\"slide{class}\" data-lines=\"{}\">{inner}</section>", escape(&lines_json(script, slide, context)))
}

fn cover(script: &DemoScript) -> String {
    let mut kind = script.kind().label().to_string();
    if !script.date.is_empty() {
        kind += &format!("・{}", japanese_date(&script.date));
    }
    format!("<p class=\"kind\">{}</p><h1>{}</h1><p class=\"summary\">{}</p>", escape(&kind), escape(&script.title), sentence_spans(&script.summary))
}

fn contents_page(contents: &[ContentsItem]) -> String {
    let items: String =
        contents.iter().map(|item| format!("<li><span class=\"chap\">{}</span>{}</li>", escape(&item.label), escape(&item.title))).collect();
    format!("<p class=\"kind\">目次</p><h1>このデモの流れ</h1><ol class=\"toc\">{items}</ol>")
}

fn points(points: &[String]) -> String {
    if points.is_empty() {
        return String::new();
    }
    let items: String = points.iter().enumerate().map(|(at, point)| format!("<li style=\"--j:{at}\">{}</li>", escape(point))).collect();
    format!("<ul class=\"points\">{items}</ul>")
}

fn screens(scene: &Scene) -> String {
    match (&scene.before, &scene.screen) {
        (Some(before), Some(after)) => format!("<div class=\"pair\">{}{}</div>", figure(before, "前"), figure(after, "後")),
        (Some(before), None) => figure(before, "前"),
        (None, Some(screen)) => figure(screen, ""),
        (None, None) => String::new(),
    }
}

fn figure(screen: &Screen, tag: &str) -> String {
    let optional = |text: &str, open: &str, close: &str| if text.is_empty() { String::new() } else { format!("{open}{}{close}", escape(text)) };
    let tag = optional(tag, "<span class=\"tag\">", "</span>");
    let caption = optional(&screen.caption, "<figcaption>", "</figcaption>");
    let (class, inner) = match screen.kind.as_str() {
        "terminal" => (" term", format!("<pre>{}</pre>", screen.body.lines().enumerate().map(terminal_line).collect::<String>())),
        "image" => {
            ("", format!("<div class=\"shot\"><img src=\"{}\" alt=\"{}\"></div>", escape(&screen.src), escape(&screen.caption)))
        }
        _ => ("", format!("<iframe sandbox=\"allow-same-origin\" tabindex=\"-1\" srcdoc=\"{}\"></iframe>", escape(&screen_document(&screen.body)))),
    };
    format!("<figure class=\"screen\">{tag}<div class=\"win{class}\"><div class=\"bar\"><i></i><i></i><i></i></div>{inner}</div>{caption}</figure>")
}

/// iframe の中の文書。sandbox に allow-scripts が無いので、書かれたスクリプトは動かない。
fn screen_document(body: &str) -> String {
    format!("<!doctype html><meta charset=\"utf-8\"><style>body{{margin:0;font-family:system-ui,sans-serif}}{FOCUS_STYLE}</style>{body}")
}

/// 端末の 1 行。コマンドと、手順の見出し（【…】だけの行）は見た目を変える。
fn terminal_line((at, line): (usize, &str)) -> String {
    let trimmed = line.trim_start();
    let class = if trimmed.starts_with('【') && trimmed.ends_with('】') {
        "step"
    } else if line.starts_with("$ ") || line.starts_with("> ") || trimmed.contains("] $ ") {
        "cmd"
    } else {
        "out"
    };
    let shown = if line.is_empty() { "&nbsp;".to_string() } else { escape(line) };
    format!("<span class=\"ln {class}\" style=\"--i:{at}\">{shown}</span>")
}

/// 1 文ずつを要素にした HTML。話している文だけを強調できるようにする。
pub fn sentence_spans(text: &str) -> String {
    sentences(text).iter().map(|sentence| format!("<span class=\"sen\">{}</span>", escape(sentence))).collect()
}

/// 画面のスクリプトに渡すセリフの一覧。t は字幕、a は音声、ms は音声が無いときの時間、x は話し終えてから待つ時間、f は強調する場所。
fn lines_json(script: &DemoScript, slide: &Slide, context: &PageContext) -> String {
    let voice = script.effective_voice();
    let item = |(at, line): (usize, &Line)| {
        let audio = (context.audio_link)(&voice.speech(&line.say)).unwrap_or_default();
        let extra = if at + 1 == slide.lines.len() { slide.extra_ms } else { 0 };
        let (text, audio, focus) = (json_string(&line.text), json_string(&audio), json_string(&line.focus));
        format!("{{\"t\":{text},\"a\":{audio},\"ms\":{},\"x\":{extra},\"f\":{focus}}}", line.subtitle_ms())
    };
    let items: Vec<String> = slide.lines.iter().enumerate().map(item).collect();
    format!("[{}]", items.join(","))
}

/// 制御文字をすべて `\u` で書く JSON の文字列。改行も `\n` ではなく `\u000a` にする（0.9.19 と同じ HTML にするため）。
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out + "\""
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_lines_have_classes() {
        let class = |line: &str| terminal_line((0, line)).split('"').nth(1).unwrap().to_string();
        assert_eq!(["$ a", "> a", " [x] $ a", " 【手順】", "a $ b", "  $ a"].map(class), ["ln cmd", "ln cmd", "ln cmd", "ln step", "ln out", "ln out"]);
        assert!(terminal_line((2, "")).ends_with("--i:2\">&nbsp;</span>"));
    }

    #[test]
    fn json_string_escapes_controls() {
        assert_eq!(json_string("a\"\\\n\tあ"), r#""a\"\\\u000a\u0009あ""#);
    }

    #[test]
    fn every_placeholder_is_filled() {
        let html = render(&DemoScript::default(), &PageContext { digest: "d", story_titles: &BTreeMap::new(), audio_link: &|_| None });
        assert!(!html.contains("{{"), "{html}");
    }
}
