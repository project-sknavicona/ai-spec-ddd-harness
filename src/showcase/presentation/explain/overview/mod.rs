//! 概要のページ：決まっていることの、図と要約。
//! 審査・承認で決めることは、要判断事項の一覧に分けてあるので、ここには書かない。

pub mod analogies;
pub mod summary;

use super::amount::{glue_numbers, reading_time, visible_chars};
use super::detail::detail_page;
use super::escape::esc;
use super::figure::{contexts, features, flows, models, object, scope, system, tested};
use super::frame::{ContentsPage, Here, navigation};
use super::labels::{bundle_title, purpose, with_no};
use super::multiline::MultilineValues;
use super::parts::{detail_href, detail_parts, raw_href};
use super::terms::{decision_titles, link_ids, mark_terms, term_notes, terms_box};
use super::writer::PageWriter;
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::domain::reasons::common_reason;
use crate::specification::domain::bundle::Stage;

/// 概要のページ。
pub fn overview_page(given: &Materials, stage: &StageMaterial) -> String {
    let values = MultilineValues::of(&stage.files);
    let mut page = PageWriter { values: values.clone(), common: common_reason(&given.spec, stage), verified: stage.verified.as_ref(), ..PageWriter::default() };
    page.push(&why_box(given, &values, false));
    page.h2("design-point", "全体の形（図）");
    page.push(&stage_figures(given, stage));
    page.push(&analogies::analogies(stage.name.stage()));
    page.h2("sheet-summary", "全体像（要約）");
    summary::summary(&mut page, given, stage);
    page.h2("design-full", "全文");
    let mut full = String::new();
    for part in detail_parts(given, stage) {
        let chars = visible_chars(&detail_page(given, stage, &part.key).html);
        full.push_str(&format!("<li><a href=\"{}\">{}</a>　<span class=\"dim\">{}</span></li>", detail_href(&stage.name, &part.key, ""), esc(&part.title), reading_time(chars)));
    }
    page.push(&format!("<ul class=\"parts\">{full}<li><a href=\"{}\">原文（YAML のファイル {} 件）</a></li></ul>", raw_href(&stage.name), stage.files.len()));

    let marked = mark_terms(&page.html, &decision_titles(given), &term_notes(given));
    let content = glue_numbers(&link_ids(&marked, &page.places));
    let name = bundle_title(&stage.name);
    let body = format!(
        "{}<h1 id=\"page-top\">{}<span class=\"sub\">概要（{}）</span></h1><p class=\"lead2\">この工程成果物で<b>決まっていること</b>です。審査・承認で<b>決めないといけないこと</b>は、別の資料（要判断事項の一覧）にあります。</p>{}{content}",
        navigation(Some(&stage.name), Here::Overview),
        esc(&name),
        purpose(stage.name.stage()),
        terms_box(&page.html)
    );
    ContentsPage { title: &format!("{}概要", esc(&with_no(&name))), contents_title: "目次", contents: &page.contents(), body: &body, footer: "sdh が YAML から機械的に作成", script: "" }.html()
}

/// 製品の目的と背景の囲み。書いていなければ、書いていないと出す。open は、背景を開いておくか。
pub fn why_box(given: &Materials, values: &MultilineValues, open: bool) -> String {
    let (purpose, background) = given.spec.context_map.as_ref().map_or(("", ""), |d| (d.value.purpose.trim(), d.value.background.trim()));
    let heading = match given.system_name() {
        Some(name) => format!("このシステム（<b>{}</b>）の目的", esc(name)),
        None => "このシステムの目的<span class=\"whymiss\">（名前が書かれていません：context-map.yaml の name）</span>".to_string(),
    };
    let shown_purpose = if purpose.is_empty() {
        "<span class=\"whymiss\">目的が書かれていません（戦略設計の context-map.yaml の purpose）</span>".to_string()
    } else {
        format!("<b>{}</b>", values.text(purpose))
    };
    let shown_background = if background.is_empty() {
        "<p class=\"whymiss\">なぜ作るのか（背景）が書かれていません（context-map.yaml の background）。何のためのシステムかが残らないと、あとで機能を追加する・やめるときの判断の根拠がありません。</p>".to_string()
    } else {
        format!("<div class=\"whyb\">{}</div>", values.text(background))
    };
    let open = if open || background.is_empty() { " open" } else { "" };
    format!("<div class=\"why\"><div class=\"whyh\">{heading}</div><p>{shown_purpose}</p><details{open}><summary>なぜ作るのか（背景）</summary>{shown_background}</details></div>")
}

/// 工程ごとの、全体の形の図。
fn stage_figures(given: &Materials, stage: &StageMaterial) -> String {
    match stage.name.stage() {
        Stage::Field => system::system_figure(given) + &scope::field_figure(given),
        Stage::Strategy => {
            // 例として、手順がいちばん多い流れの値の書き方を出す
            let map = contexts::context_figure(given);
            let strips = if map.is_empty() { String::new() } else { flows::flow_strips(given) };
            let examples = given.spec.flows.iter().map(|d| (d.value.steps.len(), object::object_figure(given, &d.value)));
            let example = examples.filter(|(_, figure)| !figure.is_empty()).max_by_key(|(steps, _)| *steps);
            map + &strips + &example.map(|(_, figure)| figure).unwrap_or_default()
        }
        Stage::Model => models::count_cards(given, stage) + &models::domain_figure(given, stage),
        Stage::Feature => features::use_case_figure(given) + &features::heat_table(given, stage),
        Stage::Verify => tested::result_meter(given, stage) + &tested::quality_figure(given, stage),
        Stage::Change | Stage::Principles => String::new(),
    }
}
