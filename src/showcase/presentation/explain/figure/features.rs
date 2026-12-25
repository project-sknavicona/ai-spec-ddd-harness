//! 機能の図：機能とコンテキストの濃淡図と、ユースケース図。

use super::MovingFigure;
use super::explained::{context_note, feature_note};
use super::spoken::{line, span};
use super::system::{actor, shown_system_name};
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::presentation::explain::context_view::{context_color, context_names, context_title, requirements_in, short_title};
use crate::showcase::presentation::explain::escape::{esc, fit, head_of};
use crate::showcase::presentation::explain::parts::detail_href;
use crate::specification::domain::feature::{Feature, Requirement};

/// 説明に出す要求の数。
const SHOWN_REQUIREMENTS: usize = 8;

/// 機能仕様。ID の順。
pub fn sorted_features(given: &Materials) -> Vec<&Feature> {
    let mut features: Vec<&Feature> = given.spec.features.iter().map(|d| &d.value).collect();
    features.sort_by(|a, b| a.id.cmp(&b.id));
    features
}

/// 行が機能、列がコンテキストの表。色の濃さは、関わる要求の数。
pub fn heat_table(given: &Materials, stage: &StageMaterial) -> String {
    let features: Vec<&Feature> = given.spec.features.iter().filter(|d| stage.has_file(&d.path)).map(|d| &d.value).collect();
    let contexts = context_names(given);
    if features.is_empty() || contexts.is_empty() {
        return String::new();
    }
    let most = features.iter().flat_map(|f| contexts.iter().map(|c| requirements_in(f, c).count())).max().unwrap_or(1).max(1);
    let heading = |c: &String| format!("<th style=\"--c:{}\" class=\"hc\" data-k=\"ctx:{}\">{}</th>", context_color(given, c), esc(c), esc(&context_title(given, c)));
    let headings: String = contexts.iter().map(heading).collect();
    let mut notes: Vec<(String, String)> = contexts.iter().map(|c| (format!("ctx:{c}"), context_note(given, c))).collect();
    let mut rows = String::new();
    for f in features {
        let id = esc(&f.id);
        let mut cells = String::new();
        for context in &contexts {
            let requirements: Vec<&Requirement> = requirements_in(f, context).collect();
            if requirements.is_empty() {
                cells.push_str("<td class=\"hm0\"></td>");
                continue;
            }
            let count = requirements.len();
            let depth = 18.0 + 70.0 * count as f64 / most as f64;
            cells.push_str(&format!("<td class=\"hm\" style=\"--c:{};--p:{depth:.0}%\" data-k=\"cell:{id}:{context} feat:{id} ctx:{context}\">{count}</td>", context_color(given, context)));
            notes.push((format!("cell:{}:{context}", f.id), cell_note(given, f, context, &requirements)));
        }
        notes.push((format!("feat:{}", f.id), feature_note(given, f)));
        rows.push_str(&format!(
            "<tr><th class=\"hf\" data-k=\"feat:{id}\"><a href=\"{}\">{id}</a> <span class=\"dim\">{}</span></th>{cells}</tr>",
            detail_href(&stage.name, &f.id, ""),
            esc(&head_of(&f.title, 22))
        ));
    }
    MovingFigure {
        stage: format!("<div class=\"scroll\"><table class=\"heat\"><thead><tr><th></th>{headings}</tr></thead><tbody>{rows}</tbody></table></div>"),
        hint: "マス目にマウスを載せると、その機能がそのコンテキストに関わる<b>要求の内容</b>が出ます。列の見出し（コンテキスト）にマウスを載せるとその列が、機能の名前にマウスを載せるとその行を強調します。".into(),
        notes,
        caption: "行が機能、列がコンテキスト。色が濃いほど、そのコンテキストに関わる要求が多い（数は要求の数）。機能の ID から、その機能の全文を開けます。".into(),
        attrs: " data-g=\"heat\"".into(),
        ..MovingFigure::default()
    }
    .html()
}

/// マス目の説明：そのコンテキストに関わる要求。
fn cell_note(given: &Materials, feature: &Feature, context: &str, requirements: &[&Requirement]) -> String {
    let count = requirements.len();
    let title = context_title(given, context);
    let shown = requirements.iter().take(SHOWN_REQUIREMENTS);
    let list: String = shown.map(|r| format!("<li><span class=\"dim\">{}</span> {}</li>", esc(&r.id), esc(&head_of(&r.ears, 50)))).collect();
    let more = if count > SHOWN_REQUIREMENTS { format!("<p class=\"dim\">ほか {} 件</p>", count - SHOWN_REQUIREMENTS) } else { String::new() };
    let heading = line(
        given,
        &format!("<b>{}</b> × <b>{}</b>：このコンテキストに関わる要求 {count} 件", esc(&head_of(&feature.title, 30)), esc(&title)),
        &format!("{}の要求のうち、{title}に関わるものは{count}件です。一覧は画面にあります。", short_title(&feature.title)),
    );
    format!("{heading}<ul>{list}</ul>{more}")
}

/// 機能の箱の幅・高さと、箱の間の横・縦の隙間。
const CASE: (f64, f64) = (270.0, 38.0);
const CASE_GAP: (f64, f64) = (24.0, 12.0);
/// システムの枠の左端。
const FRAME_LEFT: f64 = 190.0;

/// ユースケース図。機能を、要求がいちばん多く関わるコンテキストの色で塗る。
pub fn use_case_figure(given: &Materials) -> String {
    let features = sorted_features(given);
    if features.is_empty() {
        return String::new();
    }
    let contexts = context_names(given);
    let count = features.len();
    let columns = if count > 8 { 2 } else { 1 };
    let rows = count.div_ceil(columns);
    let frame_width = columns as f64 * CASE.0 + (columns as f64 - 1.0) * CASE_GAP.0 + 40.0;
    let frame_height = rows as f64 * (CASE.1 + CASE_GAP.1) + 50.0;
    let frame_right = FRAME_LEFT + frame_width;
    let width = frame_right + if columns > 1 { 140.0 } else { 20.0 };
    let actor_y = 15.0 + frame_height / 2.0;
    let system = shown_system_name(given);

    let mut svg = format!(
        "<svg viewBox=\"0 0 {width:.0} {:.0}\" class=\"fig uml\" role=\"img\" aria-label=\"ユースケース図\"><g data-l=\"1\"><rect x=\"{FRAME_LEFT}\" y=\"15\" width=\"{frame_width:.1}\" height=\"{frame_height:.1}\" rx=\"4\" class=\"ubound\"/><text x=\"{:.1}\" y=\"36\" class=\"usyst\">{}</text></g>",
        frame_height + 30.0,
        FRAME_LEFT + frame_width / 2.0,
        esc(&system)
    );
    let user = |x: f64| format!("<g data-l=\"1\" data-k=\"actor\">{}</g>", actor(x, actor_y, "利用者"));
    svg.push_str(&user(70.0));
    if columns > 1 {
        svg.push_str(&user(frame_right + 70.0));
    }
    let mut notes = vec![(
        "actor".to_string(),
        line(
            given,
            &format!("<b>利用者</b>：{} の機能 {count} 件を使います（2 列のときは、同じ利用者を右にも描いています）。", esc(&system)),
            &format!("利用者は、{system}の機能を{count}件使います。"),
        ),
    )];
    for (i, feature) in features.iter().enumerate() {
        let column = i / rows;
        let left = FRAME_LEFT + 20.0 + column as f64 * (CASE.0 + CASE_GAP.0);
        let top = 50.0 + (i % rows) as f64 * (CASE.1 + CASE_GAP.1);
        // 使う人から、機能の箱の近い側へ
        let (from, to) = if column == 0 { ("92".to_string(), left) } else { (format!("{:.1}", frame_right + 48.0), left + CASE.0) };
        let line = format!("<line x1=\"{from}\" y1=\"{actor_y:.1}\" x2=\"{to:.1}\" y2=\"{:.1}\" class=\"uline thin\"/>", top + CASE.1 / 2.0);
        svg.push_str(&use_case(given, feature, &contexts, (left, top), &line));
        notes.push((format!("feat:{}", feature.id), feature_note(given, feature)));
    }
    svg.push_str("</svg>");
    notes.extend(contexts.iter().map(|c| (format!("ctx:{c}"), context_note(given, c))));
    MovingFigure {
        layers: use_case_layers(given, &system, count, &contexts),
        stage: svg,
        notes,
        caption: format!("ユースケース図。使う人と、機能仕様 {count} 件。図の上のボタンで、表示する範囲を切り替えます。"),
        attrs: " data-g=\"usecase\"".into(),
        ..MovingFigure::default()
    }
    .html()
}

/// 機能 1 つの楕円。line は、使う人からの線。
fn use_case(given: &Materials, feature: &Feature, contexts: &[String], (left, top): (f64, f64), line: &str) -> String {
    let color = contexts.iter().max_by_key(|c| requirements_in(feature, c).count()).map_or("#999999", |c| context_color(given, c));
    let touched: Vec<String> = contexts.iter().filter(|c| requirements_in(feature, c).next().is_some()).map(|c| format!("ctx:{c}")).collect();
    let name = short_title(&feature.title);
    let (cx, cy, rx, ry) = (left + CASE.0 / 2.0, top + CASE.1 / 2.0, CASE.0 / 2.0, CASE.1 / 2.0);
    let ellipse = format!("cx=\"{cx:.1}\" cy=\"{cy:.1}\" rx=\"{rx:.1}\" ry=\"{ry:.1}\"");
    format!(
        "<g data-l=\"2\" data-k=\"feat:{} {}\">{line}<ellipse {ellipse} class=\"ucase ugray\"/><ellipse data-l=\"3\" {ellipse} style=\"fill:{color};fill-opacity:.16;stroke:{color}\" class=\"ucase\"/><text x=\"{cx:.1}\" y=\"{:.1}\" class=\"ucaset\" style=\"font-size:{:.1}px\">{}</text></g>",
        esc(&feature.id),
        esc(&touched.join(" ")),
        cy + 5.0,
        fit(&name, CASE.0 - 30.0, 13.5),
        esc(&name)
    )
}

fn use_case_layers(given: &Materials, system: &str, count: usize, contexts: &[String]) -> Vec<(String, String)> {
    let chip = |c: &String| format!("<span class=\"chip\" style=\"--c:{}\" data-k=\"ctx:{}\">{}</span>", context_color(given, c), esc(c), esc(&context_title(given, c)));
    let legend: Vec<String> = contexts.iter().map(chip).collect();
    vec![
        ("使う人".to_string(), span(given, &format!("枠が <b>{}</b>、外の人形が使う人です。", esc(system)), &format!("枠が{system}で、外の人形が、使う人です。"))),
        (
            "機能".to_string(),
            span(
                given,
                &format!("枠の中の楕円が、使う人の使う<b>機能 {count} 件</b>（機能仕様）です。楕円にマウスを載せると、要求の数と、どのコンテキストに関わるかが出ます。"),
                &format!("枠の中の楕円が、使う人の使う機能{count}件です。"),
            ),
        ),
        (
            "コンテキストの色".to_string(),
            span(
                given,
                &format!("楕円の色は、その機能の要求が<b>いちばん多く関わるコンテキスト</b>です。下のラベルにマウスを載せると、そのコンテキストに関わる機能だけを強調します：{}", legend.join(" ")),
                "楕円の色は、その機能の要求が、いちばん多く関わるコンテキストの色です。",
            ),
        ),
    ]
}
