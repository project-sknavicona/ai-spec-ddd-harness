//! 検査するフォルダーの図と、例外の割り当て。

use std::collections::BTreeMap;

use super::still_figure;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::context_chip;
use crate::showcase::presentation::explain::escape::{esc, fit};
use crate::showcase::presentation::explain::labels::layer_word;
use crate::specification::domain::field::{Field, FieldCode};

/// 1 行に並べるコンテキストの数。
const PER_ROW: usize = 6;
/// 含める範囲の、枠の内側の幅。
const INNER_WIDTH: f64 = 520.0;
/// 層 1 つの高さ。
const LAYER_HEIGHT: f64 = 17.0;

/// 重なりを除いて、初めに出た順に並べる。
pub fn distinct<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut found = vec![];
    for name in names {
        if !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// パスの先頭のフォルダー。
fn head_folder(pattern: &str) -> &str {
    pattern.split('/').next().unwrap_or("")
}

/// 含める範囲・コンテキストと層・割り当ての無いフォルダー・除く範囲の図。
pub fn scope_svg(field: &Field, code: &FieldCode) -> String {
    let contexts = distinct(field.contexts.iter().map(String::as_str).chain(code.contexts.iter().map(|m| m.context.as_str())));
    let layers = distinct(code.contexts.iter().map(|m| m.layer.as_str()));
    let is_mapped = |folder: &str| code.contexts.iter().any(|m| head_folder(&m.r#match) == head_folder(folder));
    let unmapped: Vec<&str> = code.include.iter().map(String::as_str).filter(|folder| !is_mapped(folder)).collect();

    let per = PER_ROW.min(contexts.len().max(1));
    let box_width = (INNER_WIDTH - (per as f64 - 1.0) * 8.0) / per as f64;
    let box_height = 34.0 + layers.len() as f64 * LAYER_HEIGHT;
    let rows = contexts.len().div_ceil(per).max(1);
    let below = 48.0 + rows as f64 * (box_height + 10.0);
    let inside_height = below - 8.0 + if unmapped.is_empty() { 0.0 } else { 52.0 } + 10.0;
    let outside_height = 34.0 + code.exclude.len().max(1) as f64 * 20.0;
    let width = 24.0 + INNER_WIDTH + 28.0 + 200.0 + 16.0;
    let height = (inside_height + 40.0).max(outside_height + 60.0);

    let included = format!("含める：{}", code.include.join("　"));
    let mut svg = format!(
        "<svg viewBox=\"0 0 {width} {height}\" class=\"fig\" style=\"max-width:calc({width}px * 1.25)\" role=\"img\" aria-label=\"検査するフォルダーの図\"><rect x=\"12\" y=\"12\" width=\"{}\" height=\"{inside_height}\" rx=\"10\" class=\"in\"/><text x=\"24\" y=\"36\" class=\"th\" style=\"font-size:{:.1}px\">{}</text>",
        INNER_WIDTH + 24.0,
        fit(&included, INNER_WIDTH, 14.0),
        esc(&included)
    );
    for (i, context) in contexts.iter().enumerate() {
        let x = 24.0 + (i % per) as f64 * (box_width + 8.0);
        let y = 48.0 + (i / per) as f64 * (box_height + 10.0);
        let middle = x + box_width / 2.0;
        svg.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{box_width:.1}\" height=\"{box_height:.1}\" rx=\"6\" class=\"ctx\"/><text x=\"{middle:.1}\" y=\"{:.1}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>",
            y + 20.0,
            fit(context, box_width - 10.0, 13.0),
            esc(context)
        ));
        for (j, layer) in layers.iter().enumerate() {
            let has = code.contexts.iter().any(|m| m.context == *context && m.layer == *layer);
            let layer_y = y + 28.0 + j as f64 * LAYER_HEIGHT;
            svg.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{layer_y:.1}\" width=\"{:.1}\" height=\"14\" rx=\"3\" class=\"{}\"/><text x=\"{middle:.1}\" y=\"{:.1}\" class=\"tl\" style=\"font-size:{:.1}px\">{}</text>",
                x + 5.0,
                box_width - 10.0,
                if has { "lay" } else { "lay-no" },
                layer_y + 11.0,
                fit(layer, box_width - 14.0, 10.5),
                esc(layer)
            ));
        }
    }
    let folder_width = (INNER_WIDTH - (unmapped.len() as f64 - 1.0) * 8.0) / unmapped.len() as f64;
    for (i, folder) in unmapped.iter().enumerate() {
        let x = 24.0 + i as f64 * (folder_width + 8.0);
        let text = format!("{folder}：対応なし → 未観測");
        svg.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"{below:.1}\" width=\"{folder_width:.1}\" height=\"40\" rx=\"6\" class=\"un\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>",
            x + folder_width / 2.0,
            below + 25.0,
            fit(&text, folder_width - 12.0, 13.0),
            esc(&text)
        ));
    }
    svg + &outside(field, code, outside_height) + "</svg>"
}

/// 図の右側の、検査しないもの。
fn outside(field: &Field, code: &FieldCode, height: f64) -> String {
    let left = 24.0 + INNER_WIDTH + 28.0;
    let text_x = left + 12.0;
    let mut svg = format!("<rect x=\"{left}\" y=\"12\" width=\"200\" height=\"{height}\" rx=\"10\" class=\"ex\"/><text x=\"{text_x}\" y=\"36\" class=\"th\">除く</text>");
    if code.exclude.is_empty() {
        svg.push_str(&format!("<text x=\"{text_x}\" y=\"58\" class=\"tm\">なし</text>"));
    }
    for (i, excluded) in code.exclude.iter().enumerate() {
        let y = 58.0 + i as f64 * 20.0;
        svg.push_str(&format!("<text x=\"{text_x}\" y=\"{y}\" class=\"tm\" style=\"font-size:{:.1}px\">{}</text>", fit(excluded, 176.0, 12.5), esc(excluded)));
    }
    let top = height + 24.0;
    svg + &format!(
        "<rect x=\"{left}\" y=\"{top}\" width=\"200\" height=\"44\" rx=\"10\" class=\"ex\"/><text x=\"{text_x}\" y=\"{}\" class=\"tm\">検査しないもの {} 件</text>",
        top + 27.0,
        field.out_of_field.len()
    )
}

/// 検査するフォルダーの図と、ふつうの保存場所と違う割り当て。
pub fn field_figure(given: &Materials) -> String {
    let Some(d) = &given.spec.field else { return String::new() };
    let code = d.value.code.clone().unwrap_or_default();
    let figure = still_figure(&scope_svg(&d.value, &code), "緑の枠の中が、sdh コマンドが検査するフォルダーです。枠の中の箱が、コンテキストと、その中の層です。枠の外は検査しません（検査対象外）。");
    figure + &exceptional_places(given, &code)
}

/// 多くの割り当てと違うフォルダーから始まる割り当て。無ければ空。
fn exceptional_places(given: &Materials, code: &FieldCode) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for m in &code.contexts {
        *counts.entry(head_folder(&m.r#match)).or_default() += 1;
    }
    let usual = counts.iter().max_by_key(|(_, count)| **count).map_or("", |(folder, _)| *folder);
    let exceptions: Vec<_> = code.contexts.iter().filter(|m| head_folder(&m.r#match) != usual).collect();
    if exceptions.is_empty() {
        return String::new();
    }
    let row = |m: &&crate::specification::domain::field::CodeContext| {
        format!("<li><code>{}</code><span class=\"fa\">→</span>{}<span class=\"dim\">の {} 層</span></li>", esc(&m.r#match), context_chip(given, &m.context), esc(layer_word(&m.layer)))
    };
    let rows: String = exceptions.iter().map(row).collect();
    format!(
        "<div class=\"flows\"><div class=\"glance-h\">ふつうの保存場所（<code>{usual}/{{コンテキスト}}/{{層}}/**</code>）と違う、例外の割り当て {} 件</div><ul class=\"exl\">{rows}</ul></div>",
        exceptions.len()
    )
}
