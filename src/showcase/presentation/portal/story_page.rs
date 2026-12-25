//! 要望 1 つのページ：要望、デモ、できるようになったこと、これまでの変更、図。

use super::demo_cards::{date_line, folded, history_title};
use super::stories::{features_of, results_note};
use super::story_details::developer_details;
use super::{Section, portal_page, story_title, wish};
use crate::showcase::application::viewed_project::TestResults;
use crate::showcase::domain::demo_shelf::{ListedDemo, ShelfRow};
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::story::{TestCounts, story_figure};
use crate::specification::domain::change::Change;
use crate::specification::domain::story::Story;

/// 要望のページ。shelf は、並べたデモの一覧。要望が無ければ Err で、無いことを書いたページを返す。
pub fn story_page(given: &Materials, id: &str, shelf: &[ShelfRow], tested: &TestResults) -> Result<String, String> {
    let Some(story) = given.spec.stories.iter().map(|d| &d.value).find(|story| story.id == id) else {
        let body = format!("<p>{} はありません。<a href=\"/st/\">要望の一覧へ</a></p>", esc(id));
        return Err(portal_page("要望", Section::Stories, &body));
    };
    let (latest, history) = demos_of(shelf, id);
    let demo = latest.map(|demo| format!("<a class=\"go\" href=\"/demo/#{}\">▶ どう動くかを、デモで見る</a>", esc(&demo.name)));
    let body = format!(
        "<div class=\"read\"><p><a href=\"/st/\">← 要望の一覧</a></p><h1>{}</h1><div class=\"box story\">{}</div>{}<h2>できるようになったこと</h2>{}{}<h2>図で見る</h2>{}{}</div>",
        esc(story_title(story)),
        wish(story),
        demo.unwrap_or_default(),
        achievements(given, story, &history, tested),
        history_links(&history),
        story_figure(given, std::slice::from_ref(&story.id), &tested.results),
        developer_details(given, story, tested)
    );
    Ok(portal_page(story_title(story), Section::Stories, &body))
}

/// 要望の、最新のデモと、これまでの変更。
fn demos_of<'a>(shelf: &[ShelfRow<'a>], id: &str) -> (Option<&'a ListedDemo>, Vec<&'a ListedDemo>) {
    let found = shelf.iter().find_map(|row| match row {
        ShelfRow::Story { story, latest, history, .. } if *story == id => Some((*latest, history.clone())),
        _ => None,
    });
    found.unwrap_or_default()
}

/// 要望から書いた変更要求。
pub(super) fn changes_of<'a>(given: &'a Materials, story: &Story) -> Vec<&'a Change> {
    given.spec.changes.iter().map(|change| &change.value).filter(|change| change.story == story.id).collect()
}

fn achievements(given: &Materials, story: &Story, history: &[&ListedDemo], tested: &TestResults) -> String {
    let (features, changes) = (features_of(given, story), changes_of(given, story));
    if features.is_empty() && changes.is_empty() {
        return "<div class=\"box mute\">まだ作っていません</div>".into();
    }
    // デモのある変更は「これまでの変更」に出すので、ここには並べない
    let without_demo: Vec<&Change> = changes.into_iter().filter(|change| history.iter().all(|demo| demo.change != change.id)).collect();
    if features.is_empty() && without_demo.is_empty() {
        return "<p class=\"mute\">下の「これまでの変更」を見てください。</p>".into();
    }
    let item = |title: &str, note: &str| format!("<li><b>{}</b><br><span class=\"mute\">{note}</span></li>", esc(title));
    let done: String = features.iter().map(|feature| item(&feature.title, &TestCounts::of(feature, &tested.results).text())).collect();
    let changed: String = without_demo.iter().map(|change| item(&change.title, "後から変えたこと")).collect();
    let note = if features.is_empty() { String::new() } else { results_note(tested) };
    format!("{note}<ul class=\"done\">{done}{changed}</ul>")
}

fn history_links(history: &[&ListedDemo]) -> String {
    if history.is_empty() {
        return String::new();
    }
    let link = |demo: &&ListedDemo| {
        format!("<a class=\"dt-past-a\" href=\"/demo/#{}\">{}▶ {}</a>", esc(&demo.name), date_line(demo), esc(history_title(demo)))
    };
    format!("<h2>これまでの変更（新しい順）</h2><div class=\"dt-hist\">{}</div>", folded(&history.iter().map(link).collect::<Vec<_>>()))
}
