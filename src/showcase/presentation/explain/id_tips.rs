//! ページの文の中の ID に、何の ID かの短い説明を付ける。どのページでも、本文を探さずに ID の意味が分かるようにする。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use super::escape::esc;
use super::labels::pattern_text;
use super::yaml_notes::{notes_text, relation_notes};
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::identifier::{WRITTEN_NUMBER_PATTERN, number_part};
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::decision_point::wording::{context_label, first_sentence};

/// 説明の長さの上限（字）。
const TIP_CHARS: usize = 150;
/// 受入基準の説明に入れる、操作の字数。
const WHEN_CHARS: usize = 50;

/// ID と説明。後ろに付くキーワードを除いた ID でも引ける。同じ ID が 2 つあれば、先のもの。
#[derive(Debug, Default)]
struct Tips(BTreeMap<String, String>);

impl Tips {
    fn put(&mut self, id: &str, text: String) {
        let tip = one_line(&text, TIP_CHARS);
        self.0.entry(id.to_string()).or_insert_with(|| tip.clone());
        self.0.entry(number_part(id).to_string()).or_insert(tip);
    }

    fn of(&self, id: &str) -> Option<&String> {
        self.0.get(id).or_else(|| self.0.get(number_part(id)))
    }
}

/// 空白をまとめて 1 行にし、長ければ切る。
fn one_line(text: &str, limit: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn tips_of(given: &Materials) -> Tips {
    let spec = &given.spec;
    let mut tips = Tips::default();
    put_relations(&mut tips, given);
    put_models(&mut tips, spec);
    for f in spec.flows.iter().map(|d| &d.value) {
        tips.put(&f.id, format!("流れ：{}", f.title));
        f.end_to_end.iter().for_each(|promise| tips.put(&promise.id, format!("通しの約束（{}）：{}", f.id, promise.statement)));
    }
    for f in spec.features.iter().map(|d| &d.value) {
        tips.put(&f.id, format!("機能：{}", f.title));
        f.requirements.iter().for_each(|r| tips.put(&r.id, format!("要求（{}）：{}", f.id, r.ears)));
        f.acceptance.iter().for_each(|a| tips.put(&a.id, format!("受入基準（{}）：{} → {}", a.requirement, one_line(&a.when, WHEN_CHARS), a.then)));
    }
    spec.changes.iter().for_each(|d| tips.put(&d.value.id, format!("変更要求：{}", d.value.title)));
    spec.decisions.iter().for_each(|d| tips.put(&d.value.id, format!("設計判断の記録：{}", d.value.title)));
    spec.observations.iter().for_each(|d| tips.put(&d.value.id, format!("観測記録：{}", d.value.title)));
    spec.laws.iter().flat_map(|d| &d.value.laws).for_each(|l| tips.put(&l.id, format!("この案件の法則：{}", l.title)));
    tips
}

fn put_relations(tips: &mut Tips, given: &Materials) {
    let label = |context: &str| context_label(&given.spec, context);
    for r in given.spec.context_map.iter().flat_map(|d| &d.value.relations) {
        let (upstream, downstream) = (label(&r.upstream), label(&r.downstream));
        let pattern = Some(pattern_text(&r.pattern)).filter(|text| !text.is_empty()).unwrap_or(&r.pattern);
        let note = notes_text(&relation_notes(given, &r.id));
        let about = first_sentence(if note.is_empty() { &r.rationale } else { &note });
        tips.put(&r.id, format!("関係：{upstream} → {downstream}（{pattern}）。{about}"));
        for t in &r.translations {
            tips.put(&t.id, format!("変換（{}）：値 {} の書き方を、{upstream} から {downstream} に移す", r.id, t.value));
        }
    }
}

fn put_models(tips: &mut Tips, spec: &Spec) {
    for m in spec.models.iter().map(|d| &d.value) {
        let context = context_label(spec, &m.context);
        for a in &m.aggregates {
            a.invariants.iter().for_each(|i| tips.put(&i.id, format!("不変条件（{context}・{}）：{}", a.name, i.statement)));
        }
        m.policies.iter().for_each(|p| tips.put(&p.id, format!("方針（{context}）{}：{}", p.name, p.statement)));
    }
}

/// ページの文の中の ID に、説明を付ける。
pub fn with_id_tips(given: &Materials, html: &str) -> String {
    marked_ids(&tips_of(given), html)
}

/// 中の文を変えない要素。
const KEPT_TAGS: [&str; 4] = ["script", "style", "title", "textarea"];

fn marked_ids(tips: &Tips, html: &str) -> String {
    let mut out = String::with_capacity(html.len() + html.len() / 8);
    // 中の文を変えない要素の中か。図の中では、tspan を使う
    let mut kept: Option<&str> = None;
    let mut figures = 0usize;
    let mut rest = html;
    while !rest.is_empty() {
        let is_tag = rest.starts_with('<');
        let end = if is_tag { rest.find('>').map(|at| at + 1) } else { rest.find('<') };
        let (piece, after) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after;
        if !is_tag {
            out.push_str(&if kept.is_none() { marked_text(tips, piece, figures > 0) } else { piece.to_string() });
            continue;
        }
        out.push_str(piece);
        let tag = piece.to_ascii_lowercase();
        if let Some(name) = kept {
            kept = kept.filter(|_| !tag.starts_with(&format!("</{name}")));
            continue;
        }
        kept = KEPT_TAGS.into_iter().find(|name| tag.starts_with(&format!("<{name}")) && !tag.ends_with("/>"));
        if tag.starts_with("<svg") {
            figures += 1;
        } else if tag.starts_with("</svg") {
            figures = figures.saturating_sub(1);
        }
    }
    out
}

fn marked_text(tips: &Tips, text: &str, in_figure: bool) -> String {
    static ID: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(r"(?-u:\b)[A-Z][A-Z0-9]*-{WRITTEN_NUMBER_PATTERN}(?:-[0-9]+)*(?:-[A-Z][A-Z0-9]*)*(?-u:\b)")).expect("ID の正規表現は正しい")
    });
    let element = if in_figure { "tspan" } else { "span" };
    ID.replace_all(text, |found: &regex::Captures| match tips.of(&found[0]) {
        Some(tip) => format!("<{element} class=\"idref\" data-tip=\"{}\">{}</{element}>", esc(tip), &found[0]),
        None => found[0].to_string(),
    })
    .into_owned()
}
