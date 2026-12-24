//! 仕様の全体像の図：システム関連図と、コンテキストの色で分けた機能の一覧。

use super::MovingFigure;
use super::contexts::context_figure;
use super::explained::context_note;
use super::features::{sorted_features, use_case_figure};
use super::spoken::{line, span};
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::{color_at, context_color, context_names, context_title, requirements_in};
use crate::showcase::presentation::explain::escape::{esc, fit, head_of};
use crate::specification::domain::feature::Feature;
use crate::specification::domain::field::OutOfField;
use crate::verdict::domain::decision_point::wording::first_sentence;

/// 画面に出す製品の名前。
pub fn shown_system_name(given: &Materials) -> String {
    given.system_name().unwrap_or("このシステム").to_string()
}

/// 最初のページの全体像：システム関連図・コンテキストの図・機能の一覧・ユースケース図。
pub fn system_overview(given: &Materials) -> String {
    system_figure(given) + &context_figure(given) + &features_by_context(given) + &use_case_figure(given)
}

/// 機能を、要求がいちばん多く関わるコンテキストごとに分けた一覧。機能が無ければ空。
fn features_by_context(given: &Materials) -> String {
    let contexts = context_names(given);
    let most_touched = |f: &Feature| {
        let counts = contexts.iter().enumerate().map(|(i, c)| (i, requirements_in(f, c).count()));
        // 同じ数なら、先に書いたコンテキスト
        counts.rev().max_by_key(|(_, count)| *count).filter(|(_, count)| *count > 0).map(|(i, _)| i)
    };
    let features: Vec<(Option<usize>, &Feature)> = sorted_features(given).into_iter().map(|f| (most_touched(f), f)).collect();
    let mut groups = String::new();
    // どのコンテキストにも関わらない機能は、最後に置く
    for owner in (0..contexts.len()).map(Some).chain([None]) {
        let list: Vec<String> = features.iter().filter(|(of, _)| *of == owner).map(|(_, f)| format!("<li><span class=\"dim\">{}</span> {}</li>", esc(&f.id), esc(&f.title))).collect();
        if list.is_empty() {
            continue;
        }
        let (name, color) = match owner {
            Some(i) => (context_title(given, &contexts[i]), color_at(i)),
            None => ("どのコンテキストにも関わらない".to_string(), "#999999"),
        };
        groups.push_str(&format!("<div class=\"fgrp\" style=\"--c:{color}\"><div class=\"fgh\">{}<span class=\"dim\"> の機能 {} 件</span></div><ul>{}</ul></div>", esc(&name), list.len(), list.concat()));
    }
    if groups.is_empty() {
        return String::new();
    }
    format!("<div class=\"fgrps\">{groups}</div><p class=\"lead2\">機能は、要求がいちばん多く関わるコンテキストの色で分けています。</p>")
}

/// limit 字を超えれば、「…」を含めて limit 字に切る。
fn cut(text: String, limit: usize) -> String {
    if text.chars().count() > limit { text.chars().take(limit - 1).chain(['…']).collect() } else { text }
}

/// 検査対象外の項目の書き出しから取った、外のシステムの名前。
fn external_name(item: &str) -> String {
    let first = first_sentence(item);
    let mut name = first.split(['（', '(', '、', '。']).next().unwrap_or(&first).trim();
    for ending in ["の内部の振る舞い", "側の振る舞い", "の振る舞い", "の作業を自動にする"] {
        name = name.strip_suffix(ending).unwrap_or(name);
    }
    cut(name.to_string(), 22)
}

/// 検査対象外の項目の、最初の括弧の中。
fn external_detail(item: &str) -> String {
    let first = first_sentence(item);
    let mut depth = 0usize;
    let mut detail = String::new();
    for c in first.chars().skip_while(|c| !matches!(c, '（' | '(')).skip(1) {
        match c {
            '（' | '(' => depth += 1,
            '）' | ')' if depth == 0 => break,
            '）' | ')' => depth -= 1,
            _ => {}
        }
        detail.push(c);
    }
    cut(detail, 30)
}

/// 使う人の人形。(x, y) は、人形の中心。
pub fn actor(x: f64, y: f64, label: &str) -> String {
    format!(
        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"64\" height=\"96\" rx=\"8\" class=\"uhit\"/><g class=\"uact\"><circle cx=\"{x}\" cy=\"{:.1}\" r=\"9\"/><line x1=\"{x}\" y1=\"{:.1}\" x2=\"{x}\" y2=\"{hip:.1}\"/><line x1=\"{left:.1}\" y1=\"{arm:.1}\" x2=\"{right:.1}\" y2=\"{arm:.1}\"/><line x1=\"{x}\" y1=\"{hip:.1}\" x2=\"{:.1}\" y2=\"{foot:.1}\"/><line x1=\"{x}\" y1=\"{hip:.1}\" x2=\"{:.1}\" y2=\"{foot:.1}\"/></g><text x=\"{x}\" y=\"{:.1}\" class=\"ulbl\">{}</text>",
        x - 32.0,
        y - 40.0,
        y - 26.0,
        y - 17.0,
        x - 11.0,
        x + 11.0,
        y + 42.0,
        esc(label),
        hip = y + 6.0,
        arm = y - 9.0,
        left = x - 14.0,
        right = x + 14.0,
        foot = y + 24.0
    )
}

/// 図の幅と、システムの箱の左端・幅。
const WIDTH: f64 = 900.0;
const SYSTEM_LEFT: f64 = 230.0;
const SYSTEM_WIDTH: f64 = 250.0;
/// コンテキストのラベルの高さ。
const CHIP_HEIGHT: f64 = 30.0;
/// 外のものの箱の左端・幅・高さ。
const EXTERNAL_LEFT: f64 = 580.0;
const EXTERNAL_WIDTH: f64 = 300.0;
const EXTERNAL_HEIGHT: f64 = 46.0;

/// システム関連図。真ん中にこのシステム、左に使う人、右に外で使うもの（検査対象外）を置く。
pub fn system_figure(given: &Materials) -> String {
    let contexts = context_names(given);
    let outside: Vec<&OutOfField> = given.spec.field.iter().flat_map(|d| &d.value.out_of_field).collect();
    if contexts.is_empty() && outside.is_empty() {
        return String::new();
    }
    let system = shown_system_name(given);
    let features = given.spec.features.len();
    let system_height = 56.0 + contexts.len() as f64 * (CHIP_HEIGHT + 6.0) + 10.0;
    let outside_height = outside.len() as f64 * (EXTERNAL_HEIGHT + 10.0) - 10.0;
    let height = system_height.max(outside_height).max(160.0) + 40.0;
    let top = (height - system_height) / 2.0;
    let mut notes = vec![];
    let mut svg = format!("<svg viewBox=\"0 0 {WIDTH} {height:.0}\" class=\"fig uml\" role=\"img\" aria-label=\"システム関連図\"><defs><marker id=\"ua\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"pah\"/></marker></defs>");
    svg.push_str(&system_box(given, &system, &contexts, (top, system_height), &mut notes));

    let middle = height / 2.0;
    svg.push_str(&format!(
        "<g data-l=\"2\" data-k=\"actor\">{}<line x1=\"95\" y1=\"{middle:.1}\" x2=\"{SYSTEM_LEFT}\" y2=\"{middle:.1}\" class=\"uline\" marker-end=\"url(#ua)\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"uel\">機能 {features} 件を使う</text></g>",
        actor(70.0, middle, "利用者"),
        (95.0 + SYSTEM_LEFT) / 2.0,
        middle - 8.0
    ));
    let used: String = sorted_features(given).iter().map(|f| format!("<li>{}</li>", esc(&head_of(&f.title, 30)))).collect();
    let user = line(given, &format!("<b>利用者</b>：{} の機能 {features} 件を使います。", esc(&system)), &format!("利用者は、{system}の機能を{features}件使います。一覧は画面にあります。"));
    notes.push(("actor".to_string(), format!("{user}<ul>{used}</ul>")));

    for (i, out) in outside.iter().enumerate() {
        let y = (height - outside_height) / 2.0 + i as f64 * (EXTERNAL_HEIGHT + 10.0);
        svg.push_str(&external_box(i, &out.item, y, top + system_height / 2.0));
        let name = external_name(&out.item);
        notes.push((
            format!("ext:{i}"),
            line(given, &format!("<b>{}</b>", esc(&name)), &format!("{name}は、このシステムが使う、外のものです。"))
                + &line(given, &esc(&out.item), "")
                + &line(given, &format!("<span class=\"dim\">sdh が検査しない理由：{}</span>", esc(&out.reason)), "内容と、sdhが検査しない理由は、画面にあります。"),
        ));
    }
    svg.push_str("</svg>");
    MovingFigure {
        layers: system_layers(given, &system, features, outside.len()),
        stage: svg,
        notes,
        caption: format!("システム関連図。{} と、使う人と、外で使うもの。図の上のボタンで、表示する範囲を切り替えます。", esc(&system)),
        attrs: " data-g=\"sys\"".into(),
        ..MovingFigure::default()
    }
    .html()
}

/// このシステムの箱。中にコンテキストを並べる。
fn system_box(given: &Materials, system: &str, contexts: &[String], (top, height): (f64, f64), notes: &mut Vec<(String, String)>) -> String {
    let center = SYSTEM_LEFT + SYSTEM_WIDTH / 2.0;
    let mut svg = format!(
        "<g data-l=\"1\"><rect x=\"{SYSTEM_LEFT}\" y=\"{top:.1}\" width=\"{SYSTEM_WIDTH}\" height=\"{height:.1}\" rx=\"10\" class=\"usys\"/><text x=\"{center:.1}\" y=\"{:.1}\" class=\"usyst\">{}</text><text x=\"{center:.1}\" y=\"{:.1}\" class=\"usyss\">このシステム（sdh が検査する範囲）</text></g>",
        top + 24.0,
        esc(system),
        top + 42.0
    );
    for (i, name) in contexts.iter().enumerate() {
        let y = top + 52.0 + i as f64 * (CHIP_HEIGHT + 6.0);
        let (title, color) = (context_title(given, name), context_color(given, name));
        svg.push_str(&format!(
            "<g data-l=\"1\" data-k=\"ctx:{}\"><rect x=\"{:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{CHIP_HEIGHT}\" rx=\"6\" style=\"fill:{color};fill-opacity:.14;stroke:{color}\"/><text x=\"{center:.1}\" y=\"{:.1}\" class=\"uchip\" style=\"font-size:{:.1}px\">{}</text></g>",
            esc(name),
            SYSTEM_LEFT + 16.0,
            SYSTEM_WIDTH - 32.0,
            y + 20.0,
            fit(&title, SYSTEM_WIDTH - 48.0, 14.0),
            esc(&title)
        ));
        notes.push((format!("ctx:{name}"), context_note(given, name)));
    }
    svg
}

/// 外で使うものの箱と、システムからの矢印。y は箱の上端、from は矢印の始まりの高さ。
fn external_box(index: usize, item: &str, y: f64, from: f64) -> String {
    let (name, detail) = (external_name(item), external_detail(item));
    let center = EXTERNAL_LEFT + EXTERNAL_WIDTH / 2.0;
    let name_y = y + if detail.is_empty() { 28.0 } else { 19.0 };
    let mut text = format!("<text x=\"{center:.1}\" y=\"{name_y:.1}\" class=\"uextt\" style=\"font-size:{:.1}px\">{}</text>", fit(&name, EXTERNAL_WIDTH - 14.0, 13.5), esc(&name));
    if !detail.is_empty() {
        text.push_str(&format!("<text x=\"{center:.1}\" y=\"{:.1}\" class=\"uextd\" style=\"font-size:{:.1}px\">{}</text>", y + 37.0, fit(&detail, EXTERNAL_WIDTH - 14.0, 11.5), esc(&detail)));
    }
    format!(
        "<g data-l=\"3\" data-k=\"ext:{index}\"><line x1=\"{:.1}\" y1=\"{from:.1}\" x2=\"{EXTERNAL_LEFT}\" y2=\"{:.1}\" class=\"uline dash\" marker-end=\"url(#ua)\"/><rect x=\"{EXTERNAL_LEFT}\" y=\"{y:.1}\" width=\"{EXTERNAL_WIDTH}\" height=\"{EXTERNAL_HEIGHT}\" rx=\"6\" class=\"uext\"/>{text}</g>",
        SYSTEM_LEFT + SYSTEM_WIDTH,
        y + EXTERNAL_HEIGHT / 2.0
    )
}

fn system_layers(given: &Materials, system: &str, features: usize, outside: usize) -> Vec<(String, String)> {
    let shown = esc(system);
    let layer = |name: &str, about: &str, say: &str| (name.to_string(), span(given, about, say));
    vec![
        layer(
            "このシステム",
            &format!("真ん中の箱が <b>{shown}</b> です。中の色の箱は、コンテキストです。マウスを載せると、そのコンテキストの責務が右に出ます。"),
            &format!("真ん中の箱が{system}です。中の色の箱が、コンテキストです。"),
        ),
        layer(
            "使う人",
            &format!("左の人形が、使う人です。<b>機能 {features} 件</b>を使います。人形にマウスを載せると、機能の一覧が出ます。"),
            &format!("左の人形が、使う人です。機能を{features}件使います。"),
        ),
        layer(
            "外で使うもの",
            &format!("右の点線の箱は、{shown} が使う<b>外のもの {outside} 件</b>です。sdh はここを検査しません（検査対象外）。箱にマウスを載せると、何を使い、なぜ検査しないかが出ます。"),
            &format!("右の点線の箱は、{system}が使う、外のもの{outside}件です。sdhは、ここを検査しません。"),
        ),
    ]
}
