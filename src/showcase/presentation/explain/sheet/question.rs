//! 要判断事項 1 つの表示。
//! 要判断事項の一覧と、要チェック項目のページの、両方で使う。

use super::security::security_chain;
use crate::showcase::domain::materials::{PastResolution, StageMaterial};
use crate::showcase::presentation::explain::amount::{grouped, visible_chars};
use crate::showcase::presentation::explain::escape::{esc, head_of, marked};
use crate::showcase::presentation::explain::labels::{if_undecided, kind_label};
use crate::showcase::presentation::explain::multiline::MultilineValues;
use crate::specification::domain::record_place::RESOLUTIONS_DIR;
use crate::verdict::domain::decision_point::wording::sentences;
use crate::verdict::domain::decision_point::{DecisionItem, DecisionPoint, Material};

/// この件数までの一覧は、判断の材料そのものなので畳まない。
const OPEN_COUNT: usize = 10;
/// 件数が多い一覧を、畳まずに出す字数の上限。
const OPEN_CHARS: usize = 400;
/// 項目の説明が、この字数を超えたら畳む。
const NOTE_OPEN_CHARS: usize = 160;
/// 畳んだ一覧の内容を、書き出しまで見せる件数と、ID だけを見せる件数。
const PREVIEW_HEADS: usize = 5;
const PREVIEW_IDS: usize = 12;
/// 前の対処を出す件数。
const SHOWN_PAST: usize = 3;
/// 補足に別の決定がある要素に、判定が付ける印。
const OTHER_DECISION: &str = "【補足に別の決定】";

/// 決めることの分類。どれから見るかを、読む人が決められるようにする。並びは、早見表の順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attention {
    /// 直しが要りそうな所が見つかった
    Watch,
    /// 多くの要素を、共通の理由でまとめて引き受ける
    Bulk,
    /// 中身を確認して、よいかを決める
    Check,
}

/// 分類の、並びの順。
pub const ATTENTIONS: [Attention; 3] = [Attention::Watch, Attention::Bulk, Attention::Check];

/// 直しが要りそうな所を見つける規則。
const WATCH_RULES: &[&str] =
    &["F7", "F8", "F9", "F10", "F11", "S5", "S8", "S9", "M1", "M5", "R1", "R2", "R3", "R5", "R7", "R8", "R9", "R10", "R11", "V2", "V5", "V6", "V7", "V8", "V10"];

impl Attention {
    pub fn of(point: &DecisionPoint) -> Attention {
        match point.key.rule() {
            "M4" | "R6" => Attention::Bulk,
            "S4" if point.title.contains("まとめて") => Attention::Bulk,
            rule if WATCH_RULES.contains(&rule) => Attention::Watch,
            _ => Attention::Check,
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            Attention::Watch => "watch",
            Attention::Bulk => "bulk",
            Attention::Check => "check",
        }
    }

    pub fn badge(self) -> String {
        let word = match self {
            Attention::Watch => "⚠ 気になる所",
            Attention::Bulk => "▤ まとめて引き受ける",
            Attention::Check => "？ 確認する",
        };
        format!("<span class=\"cat {}\">{word}</span>", self.class())
    }
}

/// 判断の材料の、見出しと URL。
pub fn material_link(material: &Material) -> (String, String) {
    match material {
        Material::Decision(id) => (format!("{id}（設計判断の記録）を読む"), format!("/a/{id}")),
        Material::VisualResults => ("AI の目視の結果を見る".into(), "/v/".into()),
        Material::ContextMap => (
            "コンテキストと関係の原文（context-map.yaml。コメントに理由があれば、ここで読める）を読む".into(),
            "/r/strategy#file-spec/strategic/context-map.yaml".into(),
        ),
    }
}

/// 要判断事項の中身：決めないと起きること、根拠、確認の仕方、一覧、判断の材料。
pub fn point_body(values: &MultilineValues, point: &DecisionPoint) -> String {
    let mut html = String::new();
    let consequence = if_undecided(point.key.rule());
    if !consequence.is_empty() {
        html.push_str(&format!("<div class=\"imp\">放っておくと：{}</div>", esc(consequence)));
    }
    html.push_str(&security_chain(point));
    for (name, value) in &point.evidence {
        html.push_str(&format!("<div class=\"tag\">{}：{}</div>", esc(name), values.quoted(value)));
    }
    // 一覧を開くかを決める前に、何をどう読むかが分かるように、一覧より前に出す
    let advice = sentences(&point.advice);
    let advice = if advice.len() >= 3 {
        format!("<ul>{}</ul>", advice.iter().map(|sentence| format!("<li>{}</li>", marked(sentence))).collect::<String>())
    } else {
        marked(&point.advice)
    };
    html.push_str(&format!("<div class=\"adv\">確認の仕方・直し方：{advice}</div>"));
    html.push_str(&items_html(values, &point.items));
    if !point.materials.is_empty() {
        let link = |material: &Material| {
            let (title, url) = material_link(material);
            format!("<a href=\"{}\">{}</a>", esc(&url), esc(&title))
        };
        let links: Vec<String> = point.materials.iter().map(link).collect();
        html.push_str(&format!("<div class=\"tag\">判断の材料：{}</div>", links.join("　")));
    }
    html
}

/// 見つけた規則と、人が決める理由の種類。
pub fn rule_note(point: &DecisionPoint) -> String {
    format!("<div class=\"tag\">見つけた規則 {}（{}）</div>", point.key.rule(), esc(kind_label(point.kind)))
}

fn items_html(values: &MultilineValues, items: &[DecisionItem]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let folds_notes = items.len() <= OPEN_COUNT;
    let item = |item: &DecisionItem| {
        let note = match item.note.as_str() {
            "" => String::new(),
            note if folds_notes && note.chars().count() > NOTE_OPEN_CHARS => format!(
                "<details class=\"why\"><summary>{}（続きを開く・約 {} 字）</summary><div class=\"why\">{}</div></details>",
                values.quoted(&head_of(note, 60)),
                grouped(note.chars().filter(|c| !c.is_whitespace()).count()),
                values.quoted(note)
            ),
            note => format!("<div class=\"why\">{}</div>", values.quoted(note)),
        };
        format!("<li>{}{note}</li>", values.quoted(&item.text))
    };
    let list = format!("<ul>{}</ul>", items.iter().map(item).collect::<String>());
    let chars = visible_chars(&list);
    if folds_notes || chars <= OPEN_CHARS {
        return list;
    }
    format!("{}<details class=\"items\"><summary>一覧（{} 件・約 {} 字）を開く</summary>{list}</details>", preview(items), items.len(), grouped(chars))
}

/// 畳んだ一覧に、何が入っているか。言葉の一覧は、根拠の欄に名前が出ているので空。
fn preview(items: &[DecisionItem]) -> String {
    let text_of = |item: &DecisionItem| item.text.trim_start_matches(OTHER_DECISION).to_string();
    if items.iter().all(|item| item.text.starts_with('「')) {
        return String::new();
    }
    if items.len() <= PREVIEW_HEADS {
        let head = |item: &DecisionItem| {
            let text = text_of(item);
            // ID だけの項目には、説明の書き出しを添える
            esc(&if text.chars().count() < 30 && !item.note.is_empty() { format!("{text}　{}", head_of(&item.note, 60)) } else { head_of(&text, 120) })
        };
        return format!("<div class=\"tag\">一覧の内容：<br>{}</div>", items.iter().map(head).collect::<Vec<_>>().join("<br>"));
    }
    if items.len() <= PREVIEW_IDS {
        let ids: Vec<String> = items.iter().map(|item| text_of(item).split(['（', '　', '：', '【', ' ']).next().unwrap_or("").to_string()).collect();
        return format!("<div class=\"tag\">一覧の内容：{}</div>", esc(&ids.join("・")));
    }
    String::new()
}

/// 同じ項目への、前の対処。新しい順。無ければ空。
pub fn past_resolutions(stage: &StageMaterial, point: &DecisionPoint) -> String {
    let past = stage.resolutions_of(&point.key);
    if past.is_empty() {
        return String::new();
    }
    let item = |past: &&PastResolution| {
        let day: String = past.at.chars().take(10).collect();
        let note = if past.note.is_empty() { "（理由の記録なし）".to_string() } else { format!("：{}", esc(&past.note)) };
        format!("<li><b>{}</b>（{}・{}）{note}</li>", if past.fixed { "直した" } else { "そのまま認めた" }, esc(&day), esc(&past.by))
    };
    let list: String = past.iter().rev().take(SHOWN_PAST).map(item).collect();
    let more = match past.len().saturating_sub(SHOWN_PAST) {
        0 => String::new(),
        rest => format!("<li class=\"dim\">ほかに {rest} 件（{}）</li>", esc(&resolutions_file(stage))),
    };
    format!("<div class=\"qpast\"><b>前にも出た項目です。前の対処</b><ul>{list}{more}</ul></div>")
}

/// 項目ごとの対処の記録のファイル。
pub fn resolutions_file(stage: &StageMaterial) -> String {
    stage.name.record_file(RESOLUTIONS_DIR)
}
