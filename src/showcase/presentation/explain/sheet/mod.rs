//! 要判断事項の一覧：審査・承認で人が決めることだけを並べるページ。
//! 決まっていることは概要に、細部は全文に置き、ここからはリンクする。

pub mod changes;
pub mod checks;
pub mod combined;
pub mod point;
pub mod question;
pub mod security;
pub mod steps;
pub mod verified;

use super::acceptance::acceptance_box;
use super::amount::{glue_numbers, reading_time, visible_chars};
use super::detail::detail_page;
use super::escape::esc;
use super::frame::{ContentsPage, Here, navigation};
use super::labels::{bundle_title, purpose, usual_signoff, with_no};
use super::multiline::MultilineValues;
use super::overview::summary::summary;
use super::parts::{detail_href, detail_parts, overview_href, part_of};
use super::terms::{decision_titles, link_ids, mark_terms, term_notes};
use super::writer::{PageWriter, Rendered};
use crate::showcase::domain::fingerprint::fingerprint;
use crate::showcase::domain::materials::{Baseline, Materials, StageMaterial};
use crate::showcase::domain::reasons::common_reason;
use crate::specification::domain::bundle::Stage;
use crate::verdict::domain::decision_point::DecisionPoint;
use question::{Attention, past_resolutions, point_body};

/// 要点の終わり。用語の印を付けた後で、記録のしかたに置き換える。
const POINT_END_MARK: &str = "<!--sdh-point-end-->";
/// 「前回から変わったもの」を差し込む所。
const CHANGES_MARK: &str = "<!--sdh:changes-->";
/// ページの字数を差し込む所。字数は、案内なども含めたページ全体で数える。
const AMOUNT_MARK: &str = "<!--sdh-amount-->";
/// 字数を数えるときに、差し込む字数の代わりに入れる文。
const AMOUNT_SAMPLE: &str = "約 00,000 字（読むのに約 00 分）";
/// 場所の名前に入れる、問いの字数。
const LABEL_CHARS: usize = 40;

/// 要判断事項の一覧のページ。base があれば、基点から変わったものを示す。無ければ、無い理由を書く。
pub fn sheet_page(given: &Materials, stage: &StageMaterial, base: Option<&Baseline>) -> Rendered {
    let mut now = sheet(given, stage);
    match base {
        // 変更要求は、一覧に本文を載せているので、一覧の上で見比べる
        Some(base) if stage.name.stage() == Stage::Change => {
            now.html = now.html.replace(CHANGES_MARK, "");
            let mut before = sheet(&base.materials, &base.stage);
            before.html = before.html.replace(CHANGES_MARK, "");
            super::diff::marked_page(now, &before, &base.label)
        }
        Some(base) => {
            let (section, counts) = changes::changed_elements(given, stage, base);
            now.chars += visible_chars(&section);
            now.changes = Some(counts);
            changes::insert(now, CHANGES_MARK, &section)
        }
        None => changes::insert(now, CHANGES_MARK, &changes::without_base(given, stage)),
    }
}

/// 基点との比較を差し込む前のページ。
fn sheet(given: &Materials, stage: &StageMaterial) -> Rendered {
    let is_change = stage.name.stage() == Stage::Change;
    let how = usual_signoff(stage.name.stage()).text();
    let mut page = PageWriter {
        values: MultilineValues::of(&stage.files),
        common: common_reason(&given.spec, stage),
        verified: stage.verified.as_ref(),
        ..PageWriter::default()
    };
    page.places.push(("page-top".into(), "ページの先頭（要点）".into()));
    page.h2("sheet-point", "要点");
    page.push(&point::key_points(given, stage));
    page.push(POINT_END_MARK);
    if is_change {
        page.h2("sheet-summary", "変更要求の内容");
        summary(&mut page, given, stage);
    }
    decisions(&mut page, given, stage, how);
    page.push(CHANGES_MARK);
    if let Some(verified) = &stage.verified {
        verified::verified_section(&mut page, given, stage, verified);
    }
    if !is_change {
        page.push(&format!("<p class=\"design-go\"><a href=\"{}\">この工程の概要（決まっていること）を開く</a></p>", overview_href(&stage.name)));
    }

    let detail_chars: usize = detail_parts(given, stage).iter().map(|part| visible_chars(&detail_page(given, stage, &part.key).html)).sum();
    let marked = mark_terms(&page.html, &decision_titles(given), &term_notes(given));
    let content = glue_numbers(&link_ids(&marked, &page.places));
    let name = bundle_title(&stage.name);
    let body = format!(
        "{}<h1 id=\"page-top\">{}<span class=\"sub\">{}（{how}）</span></h1>{}<p class=\"amount\">このページ：{AMOUNT_MARK}。詳細（全文）は全部で{}。</p>{content}",
        navigation(Some(&stage.name), Here::Sheet),
        esc(&name),
        purpose(stage.name.stage()),
        if is_change { acceptance_box(&given.acceptance) } else { String::new() },
        reading_time(detail_chars)
    );
    let html = ContentsPage {
        title: &format!("{}要判断事項の一覧", esc(&with_no(&name))),
        contents_title: "目次",
        contents: &page.contents(),
        body: &body,
        footer: &format!("sdh が YAML と記録から機械的に作成。表示のハッシュ値 {}", fingerprint(stage)),
        script: "",
    }
    .html()
    .replacen(POINT_END_MARK, &steps::how_to_record(given, stage), 1);
    let chars = visible_chars(&html.replace(AMOUNT_MARK, AMOUNT_SAMPLE));
    Rendered { html: html.replace(AMOUNT_MARK, &reading_time(chars)), places: page.places, changes: None, chars }
}

/// 決めることの節。
fn decisions(page: &mut PageWriter, given: &Materials, stage: &StageMaterial, how: &str) {
    page.h2("sheet-decide", &format!("この{how}で決めること（{} 件）", stage.points.len()));
    page.push(&format!("<p class=\"lead2\">sdh コマンドの規則が見つけた、人が決めることです。項目ごとに、放っておくと何が起きるかと、確認の仕方を書いています。<b>答え方</b>：どれもこのままでよければ、{how}してよい。よくないものがあれば、{how}せずに、書いた人に直してもらう。詳しく見たいときだけ「詳細で見る」から開きます。</p>"));
    if stage.points.is_empty() {
        return page.push("<p>決めることはありません（規則に当てはまるものが無い）。</p>");
    }
    page.push("<ol class=\"checks nonum\">");
    for (i, point) in stage.points.iter().enumerate() {
        let n = i + 1;
        let label: String = point.title.chars().take(LABEL_CHARS).collect();
        let id = page.id(&format!("q-{n}"), &format!("決めること {n}：{label}"));
        let attention = Attention::of(point);
        let (href, go) = place_link(given, stage, point);
        page.push(&format!(
            "<li{id} class=\"qcard {}\"><div class=\"qhead\"><b class=\"qn\">決めること {n}</b>{}</div><div class=\"qq\">{}</div><a class=\"go\" href=\"{href}\">{go}</a>{}{}</li>",
            attention.class(),
            attention.badge(),
            page.values.quoted(&point.title),
            past_resolutions(stage, point),
            point_body(&page.values, point)
        ));
    }
    page.push("</ol>");
}

/// 問いの対象が書いてある場所の URL と、リンクの文。検証の結果はこのページ、要約と図は概要、ほかは全文にある。
fn place_link(given: &Materials, stage: &StageMaterial, point: &DecisionPoint) -> (String, &'static str) {
    let place = point.key.place();
    if place.starts_with("verify-") {
        return (format!("#{}", esc(place)), "このページの検証の結果で見る");
    }
    if ["sheet-", "sum-", "common-", "map-"].iter().any(|start| place.starts_with(start)) {
        return (format!("{}#{}", overview_href(&stage.name), esc(&overview_place(place))), "概要で見る");
    }
    (detail_href(&stage.name, &part_of(given, stage, place), place), "全文で見る")
}

/// 概要の中の場所。要約の行は、図の要素（`k=` で始まる名前）に置き換える。
fn overview_place(place: &str) -> String {
    let feature = place.strip_prefix("sum-FEAT-").or_else(|| place.strip_prefix("map-FEAT-"));
    if let Some(id) = place.strip_prefix("sum-REL-") {
        return format!("k=rel:REL-{id}");
    }
    if let Some(id) = place.strip_prefix("sum-FLOW-") {
        return format!("k=flow:FLOW-{id}");
    }
    if let Some(id) = feature {
        return format!("k=feat:FEAT-{id}");
    }
    match place.strip_prefix("sum-") {
        _ if place == "sheet-relations" || place == "sheet-map" => "design-point".into(),
        Some(context) if !context.contains('-') => format!("k=ctx:{context}"),
        _ => place.to_string(),
    }
}
