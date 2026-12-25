//! 戦術設計の図：コンテキストごとの数のカードと、ドメインモデル図。

use std::collections::BTreeMap;

use super::explained::context_note;
use super::flows::{convention_html, value_in};
use super::spoken::{line, span};
use super::{MovingFigure, still_figure};
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::domain::reasons::{common_reason, is_individual};
use crate::showcase::presentation::explain::context_view::{context_color, context_title, relations};
use crate::showcase::presentation::explain::escape::{esc, head_of};
use crate::showcase::presentation::explain::labels::term_of;
use crate::showcase::presentation::explain::parts::{MAIN, detail_href};
use crate::specification::domain::model::{Aggregate, Model};
use crate::verdict::domain::decision_point::wording::first_sentence;

/// 説明に出す不変条件の数。
const SHOWN_INVARIANTS: usize = 4;

/// 工程成果物にある戦術設計。
pub fn models_in<'a>(given: &'a Materials, stage: &StageMaterial) -> Vec<&'a Model> {
    given.spec.models.iter().filter(|d| stage.has_file(&d.path)).map(|d| &d.value).collect()
}

/// 戦術設計の、不変条件と方針の理由。
pub fn rationales(model: &Model) -> impl Iterator<Item = &str> {
    let invariants = model.aggregates.iter().flat_map(|a| &a.invariants).map(|i| i.rationale.as_str());
    invariants.chain(model.policies.iter().map(|p| p.rationale.as_str()))
}

/// 集約の不変条件の数。
pub fn invariant_count(model: &Model) -> usize {
    model.aggregates.iter().map(|a| a.invariants.len()).sum()
}

/// コンテキストごとに、集約の名前と、不変条件・方針の数を並べる。
pub fn count_cards(given: &Materials, stage: &StageMaterial) -> String {
    let models = models_in(given, stage);
    if models.is_empty() {
        return String::new();
    }
    let common = common_reason(&given.spec, stage);
    let most = models.iter().map(|m| invariant_count(m).max(m.policies.len())).max().unwrap_or(1).max(1);
    let row = |name: &str, count: usize| {
        let width = count as f64 * 100.0 / most as f64;
        format!("<div class=\"mrow\"><span>{name}</span><span class=\"bar\"><span style=\"width:{width:.0}%\"></span></span><b>{count}</b></div>")
    };
    let card = |m: &&Model| {
        let individual = rationales(m).filter(|rationale| is_individual(common.as_ref(), rationale)).count();
        let flag = if individual > 0 { format!("<span class=\"cat check\">違う理由 {individual} 件</span>") } else { String::new() };
        let aggregates: String = m.aggregates.iter().map(|a| format!("<span class=\"agg\">{}</span>", term_of(given, &a.name))).collect();
        format!(
            "<div class=\"mcard\" style=\"--c:{}\"><div class=\"mh\">{}<span class=\"dim\"> {}</span>{flag}</div><div class=\"aggs\">{}</div>{}{}</div>",
            context_color(given, &m.context),
            esc(&context_title(given, &m.context)),
            esc(&m.context),
            if aggregates.is_empty() { "<span class=\"dim\">集約なし</span>" } else { &aggregates },
            row("不変条件", invariant_count(m)),
            row("方針", m.policies.len())
        )
    };
    let cards: String = models.iter().map(card).collect();
    still_figure(&format!("<div class=\"mcards\">{cards}</div>"), "コンテキストごとの、集約（一緒に扱うまとまり）と、ルールの数。棒の長さは数の多さです。")
}

/// ドメインモデル図。コンテキストの枠に集約と値オブジェクトを並べ、値を渡す先を添える。
pub fn domain_figure(given: &Materials, stage: &StageMaterial) -> String {
    let models = models_in(given, stage);
    if models.is_empty() {
        return String::new();
    }
    let mut notes = vec![];
    let mut packages = String::new();
    for m in &models {
        notes.extend(m.aggregates.iter().map(|a| (format!("agg:{}:{}", m.context, a.name), aggregate_note(given, stage, m, a))));
        notes.push((format!("ctx:{}", m.context), context_note(given, &m.context)));
        packages.push_str(&package(given, m));
    }
    let mut holders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for m in &models {
        for value in &m.value_objects {
            holders.entry(&value.name).or_default().push(&m.context);
        }
    }
    notes.extend(holders.iter().map(|(name, contexts)| (format!("vo:{name}"), value_note(given, name, contexts))));
    let layer = |name: &str, shown: &str, say: &str| (name.to_string(), span(given, shown, say));
    MovingFigure {
        layers: vec![
            layer(
                "コンテキスト",
                &format!("色の枠が、コンテキスト <b>{} つ</b>です。コンテキストの名前にマウスを載せると、その責務が右に出ます。", models.len()),
                &format!("色の枠が、コンテキスト{}つです。", models.len()),
            ),
            layer(
                "集約",
                "白い箱が<b>集約</b>（一緒に整合性を守るまとまり）です。箱にマウスを載せると、状態と、いつも守るルール（不変条件）が出ます。",
                "白い箱が集約です。集約は、一緒に更新しないと不変条件を満たさなくなるデータと処理を、1つにまとめた単位です。",
            ),
            layer(
                "値オブジェクト",
                "小さなラベルが<b>値オブジェクト</b>です。ラベルにマウスを載せると、<b>ほかのコンテキストにある同じ値</b>も強調し、コンテキストごとの書き方（規約）が出ます。",
                "小さなラベルが、値オブジェクトです。同じ値オブジェクトが、ほかのコンテキストにもあれば、マウスを載せたときに一緒に強調します。",
            ),
            layer(
                "関係と方針",
                "コンテキストごとの<b>方針</b>（手順のルール）の数と、<b>値を渡す先</b>です。",
                "コンテキストごとの方針の数と、値を渡す先です。",
            ),
        ],
        stage: format!("<div class=\"upks\">{packages}</div>"),
        notes,
        caption: "ドメインモデル図。図の上のボタンで、表示する範囲を切り替えます。".into(),
        attrs: " data-g=\"domain\"".into(),
        ..MovingFigure::default()
    }
    .html()
}

/// コンテキスト 1 つの枠。
fn package(given: &Materials, m: &Model) -> String {
    let context = esc(&m.context);
    let class = |a: &Aggregate| {
        let states = if a.states.is_empty() { String::new() } else { format!("<div class=\"ucls-r\">状態：{}</div>", esc(&a.states.join(" / "))) };
        format!(
            "<div class=\"ucls\" data-k=\"agg:{context}:{} ctx:{context}\"><div class=\"ucls-h\"><span class=\"st2\">«集約»</span><b>{}</b></div>{states}<div class=\"ucls-r\">不変条件 {} 件</div></div>",
            esc(&a.name),
            term_of(given, &a.name),
            a.invariants.len()
        )
    };
    let classes = match m.aggregates.is_empty() {
        true => "<div class=\"dim\" data-l=\"2\">集約なし</div>".to_string(),
        false => format!("<div class=\"ucls-g\" data-l=\"2\">{}</div>", m.aggregates.iter().map(class).collect::<String>()),
    };
    let values: String = m.value_objects.iter().map(|value| format!("<span class=\"uvo\" data-k=\"vo:{}\">{}</span>", esc(&value.name), term_of(given, &value.name))).collect();
    let values = if values.is_empty() { values } else { format!("<div class=\"uvos\" data-l=\"3\"><span class=\"st2\">«値»</span>{values}</div>") };
    let to: Vec<String> = relations(given).iter().filter(|r| r.upstream == m.context).map(|r| format!("→ {}（{}）", context_title(given, &r.downstream), r.id)).collect();
    let to = if to.is_empty() { String::new() } else { format!("<div class=\"upk-r\">値を渡す先：{}</div>", esc(&to.join("・"))) };
    format!(
        "<div class=\"upk\" style=\"--c:{}\"><div class=\"upk-t\" data-k=\"ctx:{context}\">{}<span class=\"dim\"> {context}</span></div><div class=\"upk-b\">{classes}{values}<div data-l=\"4\"><div class=\"upk-p\">方針 {} 件</div>{to}</div></div></div>",
        context_color(given, &m.context),
        esc(&context_title(given, &m.context)),
        m.policies.len()
    )
}

fn aggregate_note(given: &Materials, stage: &StageMaterial, m: &Model, a: &Aggregate) -> String {
    let name = term_of(given, &a.name);
    let context = context_title(given, &m.context);
    let count = a.invariants.len();
    let mut note = line(given, &format!("<b>{name}</b> <span class=\"dim\">{}の集約</span>", esc(&context)), &format!("{name}は、{context}の集約です。"));
    if !a.states.is_empty() {
        note.push_str(&line(given, &format!("状態：{}", esc(&a.states.join(" → "))), &format!("状態は{}つです。", a.states.len())));
    }
    if !a.commands.is_empty() {
        let commands: Vec<&str> = a.commands.iter().map(|c| c.name.as_str()).collect();
        note.push_str(&line(given, &format!("操作：{}", esc(&commands.join("・"))), &format!("操作は{}種類です。", commands.len())));
    }
    let say = if count == 0 { "不変条件はありません。".to_string() } else { format!("不変条件は{count}件です。一覧は画面にあります。") };
    note.push_str(&line(given, &format!("不変条件（いつも守るルール）{count} 件："), &say));
    let shown: String = a.invariants.iter().take(SHOWN_INVARIANTS).map(|i| format!("<li>{}</li>", esc(&head_of(&first_sentence(&i.statement), 60)))).collect();
    let more = if count > SHOWN_INVARIANTS { format!("<p class=\"dim\">ほか {} 件</p>", count - SHOWN_INVARIANTS) } else { String::new() };
    let href = detail_href(&stage.name, MAIN, &format!("agg-{}-{}", m.context, a.name));
    format!("{note}<ul>{shown}</ul>{more}<p><a href=\"{href}\">全文で見る</a></p>")
}

/// 値オブジェクトの説明。contexts は、その値オブジェクトがあるコンテキスト。
fn value_note(given: &Materials, name: &str, contexts: &[&str]) -> String {
    let conventions: Vec<_> = contexts.iter().map(|context| value_in(given, context, name).map(|value| &value.convention)).collect();
    let is_same = conventions.windows(2).all(|pair| pair[0] == pair[1]);
    let written = |context: &&str| {
        let convention = convention_html(value_in(given, context, name));
        format!("<li>{}：{}</li>", esc(&context_title(given, context)), if convention.is_empty() { "規約の書き込みなし" } else { &convention })
    };
    let list: String = contexts.iter().map(written).collect();
    let passed = relations(given).iter().filter(|r| r.carries.iter().any(|value| value == name));
    let passed: Vec<String> = passed.map(|r| format!("{}（{} → {}）", r.id, context_title(given, &r.upstream), context_title(given, &r.downstream))).collect();
    let term = term_of(given, name);
    let count = contexts.len();
    let mut note = line(given, &format!("<b>{term}</b>"), &format!("{term}は、値オブジェクトです。"));
    note.push_str(&line(
        given,
        &format!("{count} つのコンテキストに定義があります（強調したラベルが、同じ値オブジェクト）。"),
        &format!("{count}つのコンテキストに定義があり、書き方は{}。", if is_same { "どれも同じです" } else { "コンテキストによって違います" }),
    ));
    note.push_str(&format!("<ul>{list}</ul>"));
    if !passed.is_empty() {
        note.push_str(&line(given, &format!("この値をやり取りする関係：{}", esc(&passed.join("・"))), &format!("この値をやり取りする関係は{}件です。", passed.len())));
    }
    note
}
