//! 流れの全文：経路の図、手順ごとの説明、通しの約束。

use super::field::search_range;
use super::strategy::written_changes;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::{context_title, relations};
use crate::showcase::presentation::explain::escape::{code, esc, fit, head_of};
use crate::showcase::presentation::explain::figure::object::object_figure;
use crate::showcase::presentation::explain::labels::{DRIFT_NOTE, status_text};
use crate::showcase::presentation::explain::multiline::prose_html;
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::showcase::presentation::explain::yaml_notes::{NotedFile, inline_notes, notes_html};
use crate::specification::domain::context_map::Translation;
use crate::specification::domain::flow::Flow;
use crate::verdict::domain::decision_point::wording::{context_label, tolerance_text};

/// 1 行に並べる手順の数。横に長いまま縮めると、文字が読めなくなるので折り返す。
const PER_ROW: usize = 4;
/// 手順の箱の幅・高さと、箱の間。
const BOX_WIDTH: f64 = 150.0;
const BOX_HEIGHT: f64 = 56.0;
const GAP: f64 = 120.0;
/// 変換 1 つを書く高さ。
const LINE: f64 = 16.0;

/// 流れ 1 つのファイル。
pub fn flow(page: &mut PageWriter, given: &Materials, fl: &Flow, file: &NotedFile) {
    page.h2(&format!("flow-{}", fl.id), &format!("流れ {}：{}", fl.id, fl.title));
    page.push(&notes_html(&file.key_notes(&["steps"])));
    page.push(&format!("<p class=\"lead2\">流れがやり取りする値：{}　状態：{}</p>", code(&fl.carries), status_text(&fl.status)));
    page.push(&format!("<div class=\"card\">{}</div>", route_svg(given, fl)));
    steps(page, given, fl, file);
    page.push(&object_figure(given, fl));
    promises(page, fl, file);
    if let Some(search) = &fl.search {
        page.push(&search_range(search));
    }
}

/// 手順ごとの説明。どの手順にも書いていなければ出さない。
fn steps(page: &mut PageWriter, given: &Materials, fl: &Flow, file: &NotedFile) {
    let notes = file.step_notes();
    if notes.iter().all(Vec::is_empty) {
        return;
    }
    let mut list = String::new();
    for (i, step) in fl.steps.iter().enumerate() {
        let n = i + 1;
        let via = if step.via.is_empty() { String::new() } else { format!("（{} で受け取る）", esc(&step.via)) };
        let about = match notes.get(i) {
            Some(notes) if !notes.is_empty() => prose_html(notes),
            _ => "<span class=\"dim\">説明なし</span>".to_string(),
        };
        let id = page.id(&format!("{}-step-{n}", fl.id), &format!("{} 手順 {n}", fl.id));
        list.push_str(&format!("<li{id}><b>{}</b>{via}<div>{about}</div></li>", esc(&context_label(&given.spec, &step.context))));
    }
    page.push(&format!("<h3>手順ごとの説明</h3><ol class=\"fsteps\">{list}</ol>"));
}

fn promises(page: &mut PageWriter, fl: &Flow, file: &NotedFile) {
    page.h3(&format!("sec-e2e-{}", fl.id), "通しの約束（始めから終わりまで守る約束）");
    page.push(&notes_html(&file.key_notes(&["end_to_end"])));
    if fl.end_to_end.is_empty() {
        page.push("<p class=\"dim\">ありません。</p>");
        return;
    }
    page.push(&format!("<p class=\"note\">{DRIFT_NOTE}</p>"));
    page.table_head(&["ID", "約束", "許容差（認めるずれの上限）", "理由"]);
    for (i, p) in fl.end_to_end.iter().enumerate() {
        let statement = format!("{}{}", page.values.text(&p.statement), inline_notes(&file.item_notes(&["end_to_end"], i)));
        let cells = [code(&p.id), statement, esc(&tolerance_text(p.tolerance)), page.rationale(&p.rationale, &[])];
        page.tr(&format!("e2e-{}", p.id), &format!("通しの約束 {}：{}", p.id, head_of(&p.statement, 30)), &cells);
    }
    page.table_end();
}

/// 変換の前後で変わる項目。
fn changed_items(t: &Translation) -> String {
    let changes: Vec<String> =
        written_changes(&t.from, &t.to).into_iter().filter(|(key, ..)| t.from.get(*key) != t.to.get(*key)).map(|(key, before, after)| format!("{key}: {before}→{after}")).collect();
    format!("{} {}", t.id, if changes.is_empty() { "変化なし".to_string() } else { changes.join(", ") })
}

/// 経路の図。手順の間に、関係と変換を書く。
fn route_svg(given: &Materials, fl: &Flow) -> String {
    // 関係で変わる、流れの値の書き方
    let changes_on = |via: &str| -> Vec<String> {
        let relation = relations(given).iter().rfind(|r| r.id == via);
        relation.into_iter().flat_map(|r| &r.translations).filter(|t| t.value == fl.carries).map(changed_items).collect()
    };
    let count = fl.steps.len().max(1);
    let columns = count.min(PER_ROW) as f64;
    let width = 16.0 + columns * BOX_WIDTH + (columns - 1.0) * GAP + 16.0;
    let most = fl.steps.iter().map(|step| changes_on(&step.via).len()).max().unwrap_or(0);
    let row_height = 20.0 + BOX_HEIGHT + 16.0 + most as f64 * LINE + 34.0;
    let height = count.div_ceil(PER_ROW) as f64 * row_height - 20.0;
    let mut svg = format!(
        "<svg viewBox=\"0 0 {width} {height}\" class=\"fig\" style=\"max-width:calc({width}px * 1.25)\" role=\"img\" aria-label=\"流れの図\"><defs><marker id=\"ar2\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>"
    );
    for (i, step) in fl.steps.iter().enumerate() {
        let column = i % PER_ROW;
        let x = 16.0 + column as f64 * (BOX_WIDTH + GAP);
        let y = 20.0 + (i / PER_ROW) as f64 * row_height;
        let center = x + BOX_WIDTH / 2.0;
        let title = context_title(given, &step.context);
        let below = if step.produces.is_empty() { &step.context } else { &step.produces };
        svg.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{BOX_WIDTH}\" height=\"{BOX_HEIGHT}\" rx=\"6\" class=\"ctx\"/><text x=\"{center}\" y=\"{}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text><text x=\"{center}\" y=\"{}\" class=\"tl\" style=\"font-size:{:.1}px\">{}</text>",
            y + 23.0,
            fit(&title, BOX_WIDTH - 12.0, 15.0),
            esc(&title),
            y + 42.0,
            fit(&step.produces, BOX_WIDTH - 12.0, 12.0),
            esc(below)
        ));
        if i == 0 {
            continue;
        }
        let changes = changes_on(&step.via);
        svg.push_str(&if column > 0 { arrow_in_row((x, y), &step.via, &changes) } else { arrow_to_next_row((x, y), row_height, &step.via, &changes) });
    }
    svg + "</svg>"
}

/// 同じ行の、左の箱からの矢印。(x, y) は、着く箱の左上。
fn arrow_in_row((x, y): (f64, f64), via: &str, changes: &[String]) -> String {
    let start = x - GAP;
    let (center, middle) = (start + GAP / 2.0, y + BOX_HEIGHT / 2.0);
    let mut svg = format!(
        "<line x1=\"{start}\" y1=\"{middle}\" x2=\"{x}\" y2=\"{middle}\" class=\"edge\" marker-end=\"url(#ar2)\"/><text x=\"{center}\" y=\"{}\" class=\"el\" style=\"font-size:12px\">{}</text>",
        middle - 7.0,
        esc(via)
    );
    for (i, change) in changes.iter().enumerate() {
        let line_y = y + BOX_HEIGHT + 16.0 + i as f64 * LINE;
        svg.push_str(&format!("<text x=\"{center}\" y=\"{line_y}\" class=\"tchg\" style=\"font-size:{:.1}px\">{}</text>", fit(change, GAP + BOX_WIDTH - 10.0, 12.0), esc(change)));
    }
    svg
}

/// 前の行の右端の箱から、次の行の左端の箱への矢印。
fn arrow_to_next_row((x, y): (f64, f64), row_height: f64, via: &str, changes: &[String]) -> String {
    let from = 16.0 + (PER_ROW - 1) as f64 * (BOX_WIDTH + GAP) + BOX_WIDTH / 2.0;
    let to = x + BOX_WIDTH / 2.0;
    let turn = y - 14.0;
    let label = std::iter::once(via).chain(changes.iter().map(String::as_str)).collect::<Vec<_>>().join("　");
    format!(
        "<polyline points=\"{from},{} {from},{turn} {to},{turn} {to},{}\" class=\"edge\" fill=\"none\" marker-end=\"url(#ar2)\"/><text x=\"{}\" y=\"{}\" class=\"el\" style=\"font-size:12px\">{}</text>",
        y - row_height + BOX_HEIGHT,
        y - 2.0,
        (from + to) / 2.0,
        turn - 5.0,
        esc(&label)
    )
}
