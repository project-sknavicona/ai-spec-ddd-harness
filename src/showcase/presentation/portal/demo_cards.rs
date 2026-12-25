//! デモの一覧：全体の紹介、要望ごとの紹介、そのほかの紹介。カードを押すと、その下の枠で再生する。

use super::{sentence_lines, sentences, story_title};
use crate::showcase::domain::demo_shelf::{ListedDemo, ShelfRow};
use crate::showcase::domain::materials::Materials;
use crate::showcase::domain::shown_date::japanese_date;
use crate::showcase::presentation::explain::escape::esc;

/// 初めから見せる変更の数。
const FIRST_SHOWN: usize = 3;
/// 「さらに過去の変更を見る」で、1 回に増やす数。
const SHOWN_MORE: usize = 5;

/// デモの一覧。
pub(super) fn demo_cards(given: &Materials, shelf: &[ShelfRow]) -> String {
    let (mut products, mut stories, mut others) = (String::new(), String::new(), String::new());
    for row in shelf {
        match row {
            ShelfRow::Product(demo) => products.push_str(&product_card(given, demo)),
            ShelfRow::Story { story, latest, history, .. } => stories.push_str(&story_card(given, story, *latest, history)),
            ShelfRow::Loose(demo) => others.push_str(&card(demo, &demo.title, &demo.summary, "")),
        }
    }
    let mut html = String::from("<div class=\"dtree\">");
    if !products.is_empty() {
        html.push_str(&format!("<h2 class=\"dt-h\">全体の紹介</h2><div class=\"dt-grid dt-one\">{products}</div>"));
    }
    if !stories.is_empty() {
        html.push_str(&format!("<h2 class=\"dt-h\">要望ごとの紹介</h2><p class=\"mute\" style=\"margin-top:0\">使う人の要望ごとに分けた紹介です。見たいところだけを見るときに選んでください。</p><div class=\"dt-grid\">{stories}</div>"));
    }
    if !others.is_empty() {
        html.push_str(&format!("<h2 class=\"dt-h\">そのほかの紹介</h2><div class=\"dt-grid\">{others}</div>"));
    }
    html + "</div>"
}

fn product_card(given: &Materials, demo: &ListedDemo) -> String {
    let title = given.system_name().map_or_else(|| "全体の紹介".to_string(), |name| format!("{name} の全体の紹介"));
    card(demo, &title, if demo.about.trim().is_empty() { &demo.summary } else { &demo.about }, "")
}

/// 要望のカード。題は、台本の題ではなく、要望の題にする。
fn story_card(given: &Materials, id: &str, latest: Option<&ListedDemo>, history: &[&ListedDemo]) -> String {
    let title = given.spec.stories.iter().find(|story| story.value.id == id).map_or(id, |story| story_title(&story.value));
    let past: Vec<String> = history.iter().map(|demo| small_button(demo)).collect();
    let more = if past.is_empty() {
        String::new()
    } else {
        format!("<div class=\"dt-more\"><div class=\"dt-chg\"><p>これまでの変更（新しい順）</p>{}</div></div>", folded(&past))
    };
    match latest {
        Some(demo) => card(demo, title, &demo.summary, &more),
        None => format!(
            "<div class=\"dt-card\"><div class=\"dt-none\"><span class=\"dt-t\">{}</span><span class=\"dt-s mute\">紹介のスライドは、まだありません。</span></div>{more}</div>",
            esc(title)
        ),
    }
}

/// デモを選ぶボタンの属性。HTML が無いデモは、押せないようにする。
fn button_attributes(demo: &ListedDemo) -> String {
    let name = esc(&demo.name);
    let source = if demo.is_built { format!(" data-src=\"/demo/{name}.html\"") } else { " disabled".to_string() };
    format!("data-key=\"{name}\"{source} aria-pressed=\"false\"")
}

fn card(demo: &ListedDemo, title: &str, text: &str, more: &str) -> String {
    let play = if demo.is_broken {
        "<span class=\"bad\">台本に誤りがあり、再生できません</span>".to_string()
    } else if demo.is_built {
        format!("<span class=\"dt-m\">▶ 再生する（スライド {} 枚・{}）</span>", demo.slides, demo.length())
    } else {
        "<span class=\"bad\">まだ作られていません</span>".to_string()
    };
    // 1 文ずつの行を、さらに <br> で分ける
    let lines = sentence_lines(text);
    format!(
        "<div class=\"dt-card\"><button type=\"button\" class=\"dt-item\" {}><span class=\"dt-t\">{}</span><span class=\"dt-s\">{}</span>{play}</button>{more}</div>",
        button_attributes(demo),
        esc(title),
        sentences(&lines).collect::<Vec<_>>().join("<br>")
    )
}

/// 最初に作ったときの版と、変更点のデモのボタン。
fn small_button(demo: &ListedDemo) -> String {
    format!(
        "<button type=\"button\" class=\"dt-item dt-small\" {}>{}<span class=\"dt-t\">{}</span><span class=\"dt-s\" hidden>{}</span></button>",
        button_attributes(demo),
        date_line(demo),
        esc(history_title(demo)),
        esc(&demo.summary)
    )
}

/// 「これまでの変更」に出す題。
pub(super) fn history_title(demo: &ListedDemo) -> &str {
    if demo.is_initial { "最初に作ったときの版" } else { &demo.title }
}

/// 日付の行。分からなければ空。
pub(super) fn date_line(demo: &ListedDemo) -> String {
    if demo.date.is_empty() { String::new() } else { format!("<span class=\"dt-d\">{}</span>", esc(&japanese_date(&demo.date))) }
}

/// 長い一覧を折りたたむ。開くたびに、続きを SHOWN_MORE 件ずつ見せる。
pub(super) fn folded(items: &[String]) -> String {
    let (first, past) = items.split_at(items.len().min(FIRST_SHOWN));
    let steps = past.chunks(SHOWN_MORE);
    let closing = "</details>".repeat(steps.len());
    let step = |(at, items): (usize, &[String])| {
        let rest = past.len() - at * SHOWN_MORE;
        format!("<details class=\"dt-past\"><summary>さらに過去の変更を見る（あと {rest} 件）</summary>{}", items.concat())
    };
    first.concat() + &steps.enumerate().map(step).collect::<String>() + &closing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_history_is_folded() {
        let items = |n: usize| (0..n).map(|i| format!("[{i}]")).collect::<Vec<_>>();
        assert_eq!(folded(&items(3)), "[0][1][2]");
        let more = |rest: usize| format!("<details class=\"dt-past\"><summary>さらに過去の変更を見る（あと {rest} 件）</summary>");
        assert_eq!(folded(&items(10)), format!("[0][1][2]{}[3][4][5][6][7]{}[8][9]</details></details>", more(7), more(2)));
    }
}
