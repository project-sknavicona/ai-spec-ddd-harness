//! 図の横に出す説明。1 行ごとに、見せる文と読み上げる文を持つ。

use super::spoken::line;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::{context_color, context_names, context_title, relations, requirements_in, short_title};
use crate::showcase::presentation::explain::escape::{esc, head_of};
use crate::showcase::presentation::explain::labels::{pattern_text, term_of};
use crate::showcase::presentation::explain::parts::detail_href;
use crate::showcase::presentation::explain::yaml_notes::{notes_text, relation_notes};
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::context_map::Relation;
use crate::specification::domain::feature::Feature;
use crate::verdict::domain::decision_point::wording::first_sentence;

/// 名前を並べて読み上げる文。4 つ以上なら、3 つと数だけにする。
fn spoken_list(names: &[String]) -> String {
    const SPOKEN: usize = 3;
    if names.len() <= SPOKEN { names.join("、") } else { format!("{}など、{}つ", names[..SPOKEN].join("、"), names.len()) }
}

/// 値を渡す先か、受け取る元の行。label は見せる名前、spoken は読み上げる名前。
fn partners(given: &Materials, label: &str, spoken: &str, found: &[(&str, &Relation)]) -> String {
    if found.is_empty() {
        return line(given, &format!("{label}：なし"), &format!("{spoken}はありません。"));
    }
    let shown: Vec<String> = found.iter().map(|(name, r)| format!("{}（{}）", esc(&context_title(given, name)), esc(&r.id))).collect();
    let names: Vec<String> = found.iter().map(|(name, _)| context_title(given, name)).collect();
    line(given, &format!("{label}：{}", shown.join("・")), &format!("{spoken}は、{}です。", spoken_list(&names)))
}

/// コンテキストの説明。
pub fn context_note(given: &Materials, name: &str) -> String {
    let title = context_title(given, name);
    let mut note = line(given, &format!("<b>{}</b> <span class=\"dim\">{}</span>", esc(&title), esc(name)), &format!("{title}のコンテキストです。"));
    let context = given.spec.context_map.as_ref().and_then(|d| d.value.contexts.iter().find(|c| c.name == name));
    if let Some(context) = context.filter(|c| !c.role.is_empty()) {
        note.push_str(&line(given, &format!("役割：{}", esc(&context.role)), ""));
    }
    let models = given.spec.models.iter().filter(|d| d.value.context == name);
    let aggregates: Vec<String> = models.flat_map(|d| &d.value.aggregates).map(|a| term_of(given, &a.name)).collect();
    if !aggregates.is_empty() {
        note.push_str(&line(given, &format!("集約：{}", aggregates.join("・")), &format!("集約は{}つで、{}です。", aggregates.len(), spoken_list(&aggregates))));
    }
    let relations = relations(given);
    let to: Vec<_> = relations.iter().filter(|r| r.upstream == name).map(|r| (r.downstream.as_str(), r)).collect();
    let from: Vec<_> = relations.iter().filter(|r| r.downstream == name).map(|r| (r.upstream.as_str(), r)).collect();
    note.push_str(&partners(given, "値を渡す先", "値を渡す先", &to));
    note.push_str(&partners(given, "受け取る元", "値を受け取る元", &from));
    let counts: Vec<usize> = given.spec.features.iter().map(|d| requirements_in(&d.value, name).count()).filter(|count| *count > 0).collect();
    let (requirements, features) = (counts.iter().sum::<usize>(), counts.len());
    if requirements > 0 {
        note.push_str(&line(
            given,
            &format!("このコンテキストに関わる要求：{requirements} 件（機能 {features} 件）"),
            &format!("このコンテキストに関わる要求は{requirements}件で、機能は{features}件です。"),
        ));
    }
    note
}

/// 関係の説明。both は、逆向きの関係もあるか。
pub fn relation_note(given: &Materials, relation: &Relation, both: bool) -> String {
    let (up, down) = (context_title(given, &relation.upstream), context_title(given, &relation.downstream));
    let pattern = match pattern_text(&relation.pattern) {
        "" => &relation.pattern,
        text => text,
    };
    let values: Vec<String> = relation.carries.iter().map(|value| term_of(given, value)).collect();
    let chips: String = values.iter().map(|value| format!("<span>{value}</span>")).collect();
    let mut note = line(given, &format!("<b>{} → {}</b> <span class=\"dim\">{}</span>", esc(&up), esc(&down), esc(&relation.id)), &format!("{up}から{down}へ、値を渡す関係です。"));
    note.push_str(&line(given, &format!("型：{}", esc(pattern)), &format!("型は、{pattern}です。")));
    note.push_str(&line(
        given,
        &format!("渡す値 {} 個：<div class=\"ichips\">{chips}</div>", values.len()),
        &format!("渡す値は{}個で、{}です。", values.len(), spoken_list(&values)),
    ));
    if both {
        note.push_str(&line(
            given,
            "<span class=\"lg warn\">⇄ 逆向きの関係もあります（両方向）。この 2 つのコンテキストは互いのコードを参照してよいことになり、sdh コマンドは、その参照を境界の違反として報告しません。</span>",
            "逆向きの関係もあります。そのため、この2つのコンテキストのコードは互いを参照してよく、sdhコマンドは、その参照を違反として報告しません。",
        ));
    }
    let what = notes_text(&relation_notes(given, &relation.id));
    if !what.is_empty() {
        note.push_str(&line(given, &format!("<span class=\"iwhat\">{}</span>", esc(&what)), &what));
    }
    if !relation.rationale.trim().is_empty() {
        let why = head_of(&first_sentence(&relation.rationale), 90);
        note.push_str(&line(given, &format!("<span class=\"dim\">理由：{}</span>", esc(&why)), &format!("理由は、{why}")));
    }
    note
}

/// 機能の説明。要求が関わるコンテキストの割合を、帯で添える。
pub fn feature_note(given: &Materials, feature: &Feature) -> String {
    let (requirements, acceptance) = (feature.requirements.len(), feature.acceptance.len());
    let mut note = line(given, &format!("<b>{}</b> <span class=\"dim\">{}</span>", esc(&feature.title), esc(&feature.id)), &format!("{}の機能です。", short_title(&feature.title)));
    if feature.purpose.trim().is_empty() {
        note.push_str(&line(given, "<span class=\"whymiss\">目的（何のための機能か）が書かれていません</span>", "この機能の目的は、まだ書かれていません。"));
    } else {
        let purpose = head_of(&feature.purpose, 120);
        note.push_str(&line(given, &format!("何のため：{}", esc(&purpose)), &format!("目的は、{purpose}")));
    }
    note.push_str(&line(given, &format!("要求 {requirements} 件・受入基準 {acceptance} 件"), &format!("要求は{requirements}件、受入基準は{acceptance}件です。")));
    note.push_str(&context_shares(given, feature));
    note.push_str(&format!("<p><a href=\"{}\">この機能の全文を開く</a></p>", detail_href(&BundleName::of_stage(Stage::Feature), &feature.id, "")));
    note
}

fn context_shares(given: &Materials, feature: &Feature) -> String {
    let names = context_names(given);
    let shares: Vec<(&str, usize)> = names.iter().map(|name| (name.as_str(), requirements_in(feature, name).count())).filter(|(_, count)| *count > 0).collect();
    // 同じ数なら、先に書いたコンテキスト
    let Some(&(most, count)) = shares.iter().rev().max_by_key(|(_, count)| *count) else { return String::new() };
    let total = feature.requirements.len() as f64;
    let bar: String = shares.iter().map(|(name, count)| format!("<span style=\"width:{:.1}%;background:{}\"></span>", *count as f64 * 100.0 / total, context_color(given, name))).collect();
    let legend: String = shares.iter().map(|(name, count)| format!("<span><i style=\"background:{}\"></i>{} {count}</span>", context_color(given, name), esc(&context_title(given, name)))).collect();
    line(
        given,
        &format!("要求が関わるコンテキスト：<div class=\"ibarx\">{bar}</div><div class=\"ileg\">{legend}</div>"),
        &format!("要求がいちばん多く関わるコンテキストは、{}で、{count}件です。", context_title(given, most)),
    )
}
