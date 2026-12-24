//! 資料の入口のページ：最初のページ、要望（ストーリー）、デモ。初めて見る人が読むので、sdh の用語と仕様の ID を出さない。
//!
//! | ページ（サーバーの URL） | 作る関数 |
//! |---|---|
//! | 最初のページ（`/`） | [`top::top_page`] |
//! | 要望の一覧（`/st/`） | [`stories::stories_page`] |
//! | 要望 1 つ（`/st/<STORY>`） | [`story_page::story_page`]。開発者向けの部分は [`story_details`] |
//! | デモの一覧と再生（`/demo/`） | [`demos::demos_page`]。一覧の部分は [`demo_cards`] |
//!
//! 設計資料のページには、[`with_top_bar`] で入口への帯を付ける。

pub mod demo_cards;
pub mod demos;
pub mod stories;
pub mod story_details;
pub mod story_page;
pub mod top;

use super::explain::escape::esc;
use super::explain::guide::guide_html;
use super::explain::story::story_page_shell;
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::story::Story;

const PORTAL_CSS: &str = include_str!("portal.css");
/// 帯の目印。1 つのページに 2 回付けないために使う。
const BAR_MARK: &str = "<!--sdh-top-nav-->";

/// 帯で示す、今いる所。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Top,
    Demos,
    Stories,
    Design,
}

/// 上の帯：最初のページと、3 つの資料へのリンク。
fn top_bar(current: Section) -> String {
    let link = |section: Section, href: &str, label: &str| {
        let (current, style) =
            if section == current { (" aria-current=\"page\"", "font-weight:700;border-bottom:2px solid currentColor;") } else { ("", "") };
        format!("<a href=\"{href}\"{current} style=\"color:inherit;margin-right:18px;text-decoration:none;padding-bottom:2px;{style}\">{label}</a>")
    };
    let links = [
        link(Section::Top, "/", "トップ"),
        link(Section::Demos, "/demo/", "① デモ"),
        link(Section::Stories, "/st/", "② 要望"),
        link(Section::Design, "/spec/", "③ 設計資料"),
    ];
    format!(
        "{BAR_MARK}<div class=\"sdh-top-nav\" style=\"font:14px/1.4 system-ui,sans-serif;padding:8px 16px;border-bottom:1px solid rgba(128,128,128,.3)\"><div style=\"max-width:960px;margin:0 auto;display:flex;flex-wrap:wrap;align-items:center\">{}</div></div>",
        links.concat()
    )
}

/// 設計資料のページに、上の帯と使い方の案内を付け、「仕様の全体像」へのリンクを `/spec/` へ向ける。付いていれば、そのまま返す。
pub fn with_top_bar(html: &str) -> String {
    if html.contains(BAR_MARK) {
        return html.to_string();
    }
    let html = html.replace("href=\"/\"", "href=\"/spec/\"").replace("href=\"/#", "href=\"/spec/#");
    let html = with_bar(&html, Section::Design);
    match html.rfind("</body>") {
        Some(end) => format!("{}{}{}", &html[..end], guide_html(), &html[end..]),
        None => html,
    }
}

/// 本文の先頭に、帯を差し込む。
fn with_bar(html: &str, current: Section) -> String {
    let bar = top_bar(current);
    let Some(body) = html.find("<body") else { return bar + html };
    let Some(end) = html[body..].find('>') else { return html.to_string() };
    let (before, after) = html.split_at(body + end + 1);
    format!("{before}{bar}{after}")
}

fn portal_page(title: &str, current: Section, body: &str) -> String {
    with_bar(&story_page_shell(title, PORTAL_CSS, body), current)
}

/// 製品の名前。書いていなければ「この製品」。
fn product_name(given: &Materials) -> &str {
    given.system_name().unwrap_or("この製品")
}

/// 要望の題。書いていなければ、したいことの文。
fn story_title(story: &Story) -> &str {
    if story.title.is_empty() { &story.want } else { &story.title }
}

/// 文を「。」で分けたもの。前後の空白と、空の文は除く。
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('。').map(str::trim).filter(|sentence| !sentence.is_empty())
}

/// 1 文ずつ改行して出す。
fn sentence_lines(text: &str) -> String {
    sentences(text).map(|sentence| format!("<span style=\"display:block\">{}</span>", esc(sentence))).collect()
}

/// 要望の中身：使う人・したいこと・理由。
fn wish(story: &Story) -> String {
    let row = |heading: &str, text: &str| format!("<span class=\"ask\"><span class=\"askh\">{heading}</span><span>{text}</span></span>");
    let sentence = |text: &str| format!("{}。", esc(text.trim().trim_end_matches('。')));
    row("使う人", &esc(&story.who)) + &row("したいこと", &sentence(&story.want)) + &row("理由", &sentence(&story.so_that))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_and_guide_are_added_once() {
        let page = with_top_bar("<html><body class=\"x\"><a href=\"/\">a</a><a href=\"/#k\">b</a></body></html>");
        assert!(page.contains("<body class=\"x\"><!--sdh-top-nav-->") && page.contains("<a href=\"/spec/\">a</a><a href=\"/spec/#k\">b</a><style>"));
        assert!(page.contains("<a href=\"/\" style="));
        assert_eq!(with_top_bar(&page), page);
        assert_eq!(page.matches(&guide_html()).count(), 1);
    }
}
