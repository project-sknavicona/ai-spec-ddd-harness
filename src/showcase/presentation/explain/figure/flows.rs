//! 値がコンテキストを渡る順番：再生のデータと、流れごとの帯。

use super::spoken::{line, say_json};
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::{context_chip, context_title, is_two_way, relations};
use crate::showcase::presentation::explain::escape::{esc, head_of, json_str};
use crate::showcase::presentation::explain::labels::{pattern_text, term_of};
use crate::showcase::presentation::explain::yaml_notes::{flow_step_notes, notes_text, relation_notes};
use crate::specification::domain::flow::{Flow, FlowStep};
use crate::specification::domain::model::ValueObject;

/// コンテキストの戦術設計にある、値オブジェクト。
pub fn value_in<'a>(given: &'a Materials, context: &str, name: &str) -> Option<&'a ValueObject> {
    let model = given.spec.models.iter().find(|d| d.value.context == context)?;
    model.value.value_objects.iter().find(|value| value.name == name)
}

/// 流れが渡るコンテキストの、最初の手順。続けて同じコンテキストなら、1 つにまとめる。
/// コンテキストを書いていない手順は、先頭にあるときだけ除く。
pub fn visits(flow: &Flow) -> impl Iterator<Item = &FlowStep> {
    let visits = flow.steps.chunk_by(|a, b| a.context == b.context).map(|same| &same[0]);
    visits.skip_while(|step| step.context.is_empty())
}

/// 値オブジェクトの規約を、項目ごとに並べる。無ければ空。
pub fn convention_html(value: Option<&ValueObject>) -> String {
    let items = value.into_iter().flat_map(|value| &value.convention);
    items.map(|(key, written)| format!("<span class=\"icode\">{} = {}</span> ", esc(key), esc(written))).collect()
}

/// 流れ 1 本の、再生のデータ（JSON）。手順ごとに、図の横に出す説明を持つ。
pub fn flow_json(given: &Materials, flow: &Flow) -> String {
    let relations = relations(given);
    let comments = flow_step_notes(given, &flow.id);
    let mut steps = vec![];
    for (i, step) in flow.steps.iter().enumerate() {
        let title = context_title(given, &step.context);
        let relation = relations.iter().find(|r| i > 0 && !step.via.is_empty() && r.id == step.via);
        let mut about = String::new();
        if i == 0 {
            about.push_str(&line(given, &format!("<span class=\"dim\">流れ：{}</span>", esc(&flow.title)), &format!("{}、という流れです。", flow.title)));
        }
        about.push_str(&line(given, &format!("<b>{}</b>", esc(&title)), &format!("手順{}。{title}です。", i + 1)));
        if i == 0 {
            about.push_str(&line(given, "ここから始まります。", "ここから始まります。"));
        } else if !step.via.is_empty() {
            let from = context_title(given, &flow.steps[i - 1].context);
            let pattern = relation.map(|r| format!("（{}）", esc(pattern_text(&r.pattern)))).unwrap_or_default();
            about.push_str(&line(given, &format!("{} から、関係 {}{pattern} で受け取ります。", esc(&from), esc(&step.via)), &format!("{from}から受け取ります。")));
        }
        // 手順に説明が無ければ、通る関係の説明を出す
        let mut what = comments.get(i).map(|notes| notes_text(notes)).unwrap_or_default();
        if what.is_empty() && i > 0 && !step.via.is_empty() {
            what = notes_text(&relation_notes(given, &step.via));
        }
        if !what.is_empty() {
            about.push_str(&line(given, &format!("<span class=\"iwhat\">{}</span>", esc(&what)), &what));
        }
        if !step.produces.is_empty() {
            about.push_str(&line(given, &format!("ここで作るもの：{}", esc(&step.produces)), &format!("ここで、{}を作ります。", term_of(given, &step.produces))));
        }
        let convention = convention_html(value_in(given, &step.context, &flow.carries));
        if !convention.is_empty() {
            about.push_str(&format!("<p>値「{}」の、このコンテキストでの書き方：<br>{convention}</p>", term_of(given, &flow.carries)));
        }
        let warned = relation.is_some_and(|r| is_two_way(relations, r));
        steps.push(format!("{{\"c\":{},\"v\":{},\"w\":{warned},\"h\":{}}}", json_str(&step.context), json_str(&step.via), json_str(&about)));
    }
    let promises = flow.end_to_end.len();
    format!(
        "{{\"id\":{},\"t\":{},\"e\":{},\"end\":{},\"steps\":[{}]}}",
        json_str(&flow.id),
        json_str(&flow.title),
        json_str(&format!("終点まで進みました。この経路で守る通しの約束は {promises} 件です。")),
        say_json(given, &format!("最後まで値をやり取りしました。この流れで守る通しの約束は{promises}件です。")),
        steps.join(",")
    )
}

/// 流れごとに、通るコンテキストを色のラベルで並べた帯。
pub fn flow_strips(given: &Materials) -> String {
    let flows = &given.spec.flows;
    if flows.is_empty() {
        return String::new();
    }
    let row = |flow: &Flow| {
        let mut chips: Vec<String> = visits(flow).map(|step| context_chip(given, &step.context)).collect();
        // 除いた手順から受け取ったことは、先頭の矢印で示す
        if !chips.is_empty() && flow.steps[0].context.is_empty() {
            chips.insert(0, String::new());
        }
        format!(
            "<li><span class=\"fid\">{0}<br><button type=\"button\" class=\"iplay\" data-play-flow=\"{0}\" title=\"上の図で、値がやり取りされる順番を再生する\">▶ 図で再生</button></span><span class=\"fti\">{1}</span><span class=\"fch\">{2}</span><span class=\"fn\">約束 {3} 件</span></li>",
            esc(&flow.id),
            esc(&head_of(&flow.title, 30)),
            chips.join("<span class=\"fa\">→</span>"),
            flow.end_to_end.len()
        )
    };
    let rows: String = flows.iter().map(|d| row(&d.value)).collect();
    format!("<div class=\"flows\"><div class=\"glance-h\">流れ {} 本：値を、どのコンテキストの順にやり取りするか</div><ul>{rows}</ul></div>", flows.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_context_in_a_row_is_one_visit() {
        let step = |context: &str| FlowStep { context: context.into(), ..FlowStep::default() };
        let flow = |contexts: &[&str]| Flow { steps: contexts.iter().map(|c| step(c)).collect(), ..Flow::default() };
        let visited = |contexts: &[&str]| visits(&flow(contexts)).map(|step| step.context.clone()).collect::<Vec<_>>();
        assert_eq!(visited(&["a", "a", "b", "a"]), ["a", "b", "a"]);
        assert_eq!(visited(&["", "", "a", "", "b"]), ["a", "", "b"]);
    }
}
