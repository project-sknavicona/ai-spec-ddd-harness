//! 全文のページ。工程成果物のファイルを、図と表に起こす。

pub mod contracts;
mod environment;
pub mod feature;
pub mod field;
pub mod flow;
pub mod model;
pub mod other;
pub mod quality;
pub mod strategy;
pub mod test_excerpt;
pub mod tested;

use super::diff::marked_page;
use super::escape::{code, esc, head_of};
use super::frame::{ContentsPage, Here, navigation};
use super::labels::{bundle_title, with_no};
use super::multiline::MultilineValues;
use super::parts::{DetailPart, EVERYTHING, PREVIOUS, QUALITY, detail_href, detail_parts, files_line, part_files};
use super::terms::{decision_titles, link_ids, mark_terms, term_notes};
use super::writer::{PageWriter, Place, Rendered};
use super::yaml_notes::NotedFile;
use crate::showcase::domain::fingerprint::fingerprint;
use crate::showcase::domain::materials::{Baseline, Materials, SourceText, StageMaterial};
use crate::showcase::domain::reasons::common_reason;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::document::Document;
use crate::specification::domain::flow::Flow;
use crate::verdict::domain::confirmed::SignoffStatus;

/// ページに並べる順の、ファイルの場所。ここに無いファイルは最後に置く。
const FILE_ORDER: [&str; 9] = [
    "spec/field.yaml",
    "spec/strategic/context-map.yaml",
    "spec/strategic/glossary.yaml",
    "spec/flows/",
    "spec/contexts/",
    "spec/laws.yaml",
    "spec/polestars.yaml",
    "spec/features/",
    "spec/changes/",
];

/// 全文のページ。part は [`detail_parts`] の名前か、すべてを 1 つにした [`EVERYTHING`]。
pub fn detail_page(given: &Materials, stage: &StageMaterial, part: &str) -> Rendered {
    let mut page = PageWriter {
        values: MultilineValues::of(&stage.files),
        common: common_reason(&given.spec, stage),
        verified: stage.verified.as_ref(),
        ..PageWriter::default()
    };
    let parts = detail_parts(given, stage);
    let mut files = part_files(given, stage, part);
    let listed_files = files_line(&files);
    opening(&mut page, given, stage, part, &parts);
    files.sort_by_key(|file| (FILE_ORDER.iter().position(|place| file.path.starts_with(place)).unwrap_or(FILE_ORDER.len()), &file.path));
    write_files(&mut page, given, &files);
    if part == QUALITY {
        quality::quality(&mut page, given);
    }
    let mut common = String::new();
    if let Some(reason) = &page.common {
        common = format!(
            "<div class=\"note\" id=\"common-rationale\"><b>共通の理由</b>：多くの要素に共通の理由「{}」は、表では<span class=\"cmn\">共通の理由</span>と略します。そのあとに「補足：」として続く文が、その要素だけの理由です。数と内訳は、概要の要約にあります。</div>",
            esc(reason.as_str())
        );
        page.places.insert(0, ("common-rationale".to_string(), "共通の理由".to_string()));
    }
    let content = link_ids(&mark_terms(&page.html, &decision_titles(given), &term_notes(given)), &page.places);
    let title = parts.iter().find(|shown| shown.key == part).map_or("全文", |shown| &shown.title);
    let name = bundle_title(&stage.name);
    let body = format!(
        "{}<div class=\"nav dnav\">{}</div><h1>{}<span class=\"sub\">全文：{}</span></h1>{listed_files}{common}{content}",
        navigation(Some(&stage.name), Here::Detail(title)),
        other_parts(&stage.name, &parts, part),
        esc(&name),
        esc(title)
    );
    let html = ContentsPage {
        title: &format!("{}詳細：{}", esc(&with_no(&name)), esc(title)),
        contents_title: "目次",
        contents: &page.contents(),
        body: &body,
        footer: &format!("sdh が YAML から機械的に作成。表示のハッシュ値 {}", fingerprint(stage)),
        script: "",
    }
    .html();
    Rendered { html, places: page.places, changes: None, chars: 0 }
}

/// 全文のページに、基点との違いの印を付ける。基点が無ければ、印の無いページ。
pub fn compared_page(given: &Materials, stage: &StageMaterial, part: &str, base: Option<&Baseline>) -> Rendered {
    let now = detail_page(given, stage, part);
    match base {
        Some(base) => marked_page(now, &detail_page(&base.materials, &base.stage, part), &base.label),
        None => now,
    }
}

/// 前の工程の再掲の断りと、機能仕様に入る流れ。
fn opening(page: &mut PageWriter, given: &Materials, stage: &StageMaterial, part: &str, parts: &[DetailPart]) {
    let has_previous = parts.iter().any(|shown| shown.key == PREVIOUS);
    if part == PREVIOUS || (part == EVERYTHING && has_previous) {
        reprint_note(page, given, stage);
    } else if stage.name.stage() == Stage::Feature && !has_previous && (part == EVERYTHING || parts.first().is_some_and(|first| first.key == part)) {
        // 前の工程の再掲のページが無ければ、最初のページに置く
        flows_in_features(page, given, stage);
    }
}

/// 前の工程の再掲であること、確認し直す理由、前の工程の状態。
fn reprint_note(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let is_model = stage.name.stage() == Stage::Model;
    let what = if is_model { "検査範囲と戦略設計" } else { "関わる流れと戦術設計" };
    let previous = stage.name.previous().unwrap_or(BundleName::of_stage(Stage::Field));
    let before = format!("前の工程（{}）の{}は", bundle_title(&previous), given.signoff_kind(&previous).text());
    let state = match given.status(&previous) {
        SignoffStatus::Valid => format!("{before}有効です（記録の後に変わっていません）。読み直す必要はありません。"),
        SignoffStatus::Stale => format!("{before}、まだ有効ではありません（失効）。"),
        SignoffStatus::Missing => format!("{before}、まだ有効ではありません（まだ記録が無い）。"),
    };
    let id = page.id("reprint", "前の工程の再掲");
    page.push(&format!(
        "<div class=\"note\"{id}>このページは、前の工程の再掲です（{what}）。{}の承認では、この工程が使う前の工程の内容も確認し直します。{state}</div>",
        esc(&bundle_title(&stage.name))
    ));
    if !is_model {
        flows_in_features(page, given, stage);
    }
}

/// 機能仕様に入る流れと、どの要求も関わらない流れ。
fn flows_in_features(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let flows = &given.spec.flows;
    if flows.is_empty() {
        return;
    }
    let (included, left): (Vec<_>, Vec<_>) = flows.iter().partition(|d| stage.has_file(&d.path));
    let names = |flows: &[&Document<Flow>]| match flows.is_empty() {
        true => "なし".to_string(),
        false => flows.iter().map(|d| format!("{}（{}）", code(&d.value.id), esc(&d.value.title))).collect::<Vec<_>>().join("、"),
    };
    let id = page.id("feat-flows", "機能仕様に入る流れと入らない流れ");
    page.push(&format!(
        "<div class=\"note\"{id}>流れ {} 本のうち、機能仕様の要求が関わる {} 本を下に載せます。<div>載せる流れ：{}</div><div>載せない流れ（どの要求も関わらない）：{}</div></div>",
        flows.len(),
        included.len(),
        names(&included),
        names(&left)
    ));
}

fn write_files(page: &mut PageWriter, given: &Materials, files: &[&SourceText]) {
    let spec = &given.spec;
    let is = |path: Option<&str>, source: &SourceText| path == Some(source.path.as_str());
    let mut wrote_models = false;
    for source in files {
        let path = &source.path;
        let file = NotedFile::new(path, &source.text);
        if is(spec.field.as_ref().map(|d| d.path.as_str()), source) {
            field::field(page, given, &file);
        } else if is(spec.context_map.as_ref().map(|d| d.path.as_str()), source) {
            strategy::context_map(page, given, &file);
        } else if is(spec.glossary.as_ref().map(|d| d.path.as_str()), source) {
            strategy::glossary(page, given, &file);
        } else if let Some(d) = spec.flows.iter().find(|d| d.path == *path) {
            flow::flow(page, given, &d.value, &file);
        } else if spec.models.iter().any(|d| d.path == *path) {
            // 値の規約をコンテキストどうしで比べるので、戦術設計はまとめて書く
            if !wrote_models {
                model::models(page, given, files);
                wrote_models = true;
            }
        } else if is(spec.laws.as_ref().map(|d| d.path.as_str()), source) {
            model::laws(page, given);
        } else if is(spec.polestars.as_ref().map(|d| d.path.as_str()), source) {
            model::polestars(page, given);
        } else if let Some(d) = spec.features.iter().find(|d| d.path == *path) {
            match page.verified {
                Some(verified) => tested::tested_feature(page, given, &d.value, verified),
                None => feature::feature(page, &d.value, &file),
            }
        } else if let Some(d) = spec.changes.iter().find(|d| d.path == *path) {
            other::change(page, &d.value);
        } else {
            other::other_file(page, source, &file);
        }
    }
}

/// ほかの全文のページへのリンク。ページが 1 つなら空。
fn other_parts(name: &BundleName, parts: &[DetailPart], part: &str) -> String {
    if parts.len() < 2 {
        return String::new();
    }
    let at = parts.iter().position(|shown| shown.key == part);
    let link = |to: Option<&DetailPart>, mark: &str| {
        to.map(|to| format!("<a href=\"{}\">{mark} {}</a>", detail_href(name, &to.key, ""), esc(&head_of(&to.title, 30)))).unwrap_or_default()
    };
    let item = |shown: &DetailPart| match shown.key == part {
        true => format!("<li><b>{}</b></li>", esc(&shown.title)),
        false => format!("<li><a href=\"{}\">{}</a></li>", detail_href(name, &shown.key, ""), esc(&shown.title)),
    };
    format!(
        "<span class=\"pn\">{}</span><span class=\"pn\">{}</span><details class=\"allparts\"><summary>ほかの部分へ（{} ページ）</summary><ul>{}</ul></details>",
        link(at.and_then(|at| at.checked_sub(1)).and_then(|at| parts.get(at)), "←"),
        link(at.and_then(|at| parts.get(at + 1)), "→"),
        parts.len(),
        parts.iter().map(item).collect::<String>()
    )
}

/// 同じ場所が無ければ足す。
pub fn add_places(places: &mut Vec<Place>, more: Vec<Place>) {
    for place in more {
        if !places.iter().any(|(id, _)| *id == place.0) {
            places.push(place);
        }
    }
}
