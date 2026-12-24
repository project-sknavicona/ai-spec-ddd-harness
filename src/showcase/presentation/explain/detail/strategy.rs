//! 戦略設計の全文：コンテキスト・関係・変換と、業務の用語。

use std::collections::{BTreeMap, BTreeSet};

use super::contracts::ContractSide;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::{code, codes, esc};
use crate::showcase::presentation::explain::figure::contexts::relation_figure;
use crate::showcase::presentation::explain::figure::scope::distinct;
use crate::showcase::presentation::explain::labels::{pattern_text, source_text, status_text};
use crate::showcase::presentation::explain::overview::why_box;
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::showcase::presentation::explain::yaml_notes::{NotedFile, inline_notes, notes_html};
use crate::specification::domain::context_map::{ContextMap, Relation, Translation};

/// コンテキストが 1 つも無いときの、空の図。
fn empty_figure(map: &ContextMap) -> String {
    let (width, height) = if map.relations.is_empty() { (186, 82) } else { (182, 16) };
    format!(
        "<svg viewBox=\"0 0 {width} {height}\" class=\"fig\" style=\"max-width:calc({width}px * 1.25)\" role=\"img\" aria-label=\"コンテキスト図\"><defs><marker id=\"ar\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs></svg>"
    )
}

/// 関係の地図のファイル。
pub fn context_map(page: &mut PageWriter, given: &Materials, file: &NotedFile) {
    let Some(d) = &given.spec.context_map else { return };
    let map = &d.value;
    page.h2("cm-why", "目的と背景");
    page.push(&why_box(given, &page.values.clone(), true));
    page.h2("cm-map", "コンテキスト図");
    page.push(if map.relations.is_empty() {
        "<p class=\"lead2\">関係（relations）が書かれていないので、矢印はありません。</p>"
    } else {
        "<p class=\"lead2\">矢印は、上流（用語や値を決める側）から下流（受け取る側）へ向きます。</p>"
    });
    let figure = relation_figure(given);
    if figure.is_empty() {
        page.push(&format!("<div class=\"card\">{}</div>", empty_figure(map)));
        tables(page, map, file);
    } else {
        // 図を画面に固定したまま、下の表を読む。表の行と図の要素は、マウスを載せると互いに強調する
        page.push(&format!("<div class=\"ilink\"><div class=\"ilink-f\">{figure}<p class=\"ilink-note\">図は、表を読むあいだ画面に固定されています。表の行にマウスを載せると図の同じ所を強調し、図にマウスを載せると関わる行だけが残ります。</p></div><div class=\"ilink-t\">"));
        let start = page.html.len();
        tables(page, map, file);
        let written = page.html.split_off(start);
        page.push(&link_rows_to_figure(written, map));
        page.push("</div></div>");
    }
    ContractSide::Public.section(page, given);
}

/// 表の行に、図の要素のキーを付ける。
fn link_rows_to_figure(mut html: String, map: &ContextMap) -> String {
    let mut link = |id: String, keys: String| html = html.replacen(&format!(" id=\"{id}\""), &format!(" id=\"{id}\" data-k=\"{keys}\""), 1);
    for context in &map.contexts {
        link(format!("cm-ctx-{}", context.name), format!("ctx:{}", esc(&context.name)));
    }
    for r in &map.relations {
        let keys = format!("rel:{} ctx:{} ctx:{}", esc(&r.id), esc(&r.upstream), esc(&r.downstream));
        link(format!("rel-{}", r.id), keys.clone());
        for t in &r.translations {
            link(format!("tr-{}", t.id), keys.clone());
        }
    }
    html
}

fn tables(page: &mut PageWriter, map: &ContextMap, file: &NotedFile) {
    page.h2("sec-cm-contexts", &format!("コンテキスト（{} つ）", map.contexts.len()));
    page.push(&notes_html(&file.key_notes(&["contexts"])));
    page.table_head(&["名前", "見出しと責務", "状態", "役割", "層"]);
    for (i, c) in map.contexts.iter().enumerate() {
        let title = format!("{}{}", page.values.or_dash(&c.title), inline_notes(&file.item_notes(&["contexts"], i)));
        let cells = [format!("<b>{}</b>", esc(&c.name)), title, status_text(&c.status), page.values.or_dash(&c.role), esc(&c.layers.join(", "))];
        page.tr(&format!("cm-ctx-{}", c.name), &format!("コンテキスト {}", c.name), &cells);
    }
    page.table_end();

    page.h2("sec-cm-relations", &format!("関係（{} 件）", map.relations.len()));
    page.push(&notes_html(&file.key_notes(&["relations"])));
    if map.relations.is_empty() {
        page.push("<p class=\"dim\">ありません。</p>");
        return;
    }
    page.table_head(&["ID", "上流 → 下流", "型", "やり取りする値", "状態"]);
    for (i, r) in map.relations.iter().enumerate() {
        let cells = [
            format!("{}{}", code(&r.id), inline_notes(&file.item_notes(&["relations"], i))),
            format!("{} → {}", esc(&r.upstream), esc(&r.downstream)),
            with_meaning(&r.pattern, pattern_text(&r.pattern)),
            codes(&r.carries),
            status_text(&r.status),
        ];
        page.tr(&format!("rel-{}", r.id), &format!("関係 {}（{} → {}）", r.id, r.upstream, r.downstream), &cells);
    }
    page.table_end();
    translations(page, map);
}

/// 書いた値の下に、意味を添える。意味が無ければ値だけ。
fn with_meaning(written: &str, meaning: &str) -> String {
    if meaning.is_empty() { esc(written) } else { format!("{}<div class=\"dim\">{meaning}</div>", esc(written)) }
}

fn translations(page: &mut PageWriter, map: &ContextMap) {
    let translations: Vec<(&Relation, &Translation)> = map.relations.iter().flat_map(|r| r.translations.iter().map(move |t| (r, t))).collect();
    if translations.is_empty() {
        return;
    }
    page.h2("sec-cm-translations", &format!("変換（{} 件）", translations.len()));
    page.push("<p class=\"lead2\">値がコンテキストをまたぐときの、変換の規則です。前後で変わる項目に色を付けています。</p>");
    page.table_head(&["ID", "関係", "値", "計算の元", "前 → 後", "理由"]);
    for (r, t) in translations {
        let changes = written_changes(&t.from, &t.to).into_iter().map(|(key, before, after)| {
            let class = if before != after { " class=\"chg\"" } else { "" };
            format!("<div{class}>{}：{} → {}</div>", esc(key), esc(before), esc(after))
        });
        let cells = [
            code(&t.id),
            format!("{}（{} → {}）", code(&r.id), esc(&r.upstream), esc(&r.downstream)),
            esc(&t.value),
            with_meaning(&t.source, source_text(&t.source)),
            changes.collect(),
            page.rationale(&t.rationale, &t.basis),
        ];
        page.tr(&format!("tr-{}", t.id), &format!("変換 {}", t.id), &cells);
    }
    page.table_end();
}

/// 変換の前後の規約を、項目ごとに並べる。書いていない側は「―」。
pub fn written_changes<'a>(from: &'a BTreeMap<String, String>, to: &'a BTreeMap<String, String>) -> Vec<(&'a str, &'a str, &'a str)> {
    let keys: BTreeSet<&String> = from.keys().chain(to.keys()).collect();
    let value = |side: &'a BTreeMap<String, String>, key: &String| side.get(key).map_or("―", String::as_str);
    keys.into_iter().map(|key| (key.as_str(), value(from, key), value(to, key))).collect()
}

/// 業務の用語のファイル。
pub fn glossary(page: &mut PageWriter, given: &Materials, file: &NotedFile) {
    let Some(d) = &given.spec.glossary else { return };
    let terms = &d.value.terms;
    page.h2("sec-glossary", &format!("業務の用語（{} 語）", terms.len()));
    page.push("<p class=\"lead2\">同じ用語がコンテキストによって違う意味になるときは、意味を並べて書きます。</p>");
    page.push(&notes_html(&file.key_notes(&["terms"])));
    let contexts = distinct(terms.iter().flat_map(|t| &t.meanings).map(|m| m.context.as_str()));
    page.table_head(&[&["用語", "コードの名前"], contexts.as_slice()].concat());
    for (i, t) in terms.iter().enumerate() {
        let term = format!("<b>{}</b>{}", esc(&t.term), inline_notes(&file.item_notes(&["terms"], i)));
        let mut cells = vec![term, if t.code_name.is_empty() { "―".into() } else { code(&t.code_name) }];
        for context in &contexts {
            let meanings: Vec<String> = t.meanings.iter().filter(|m| m.context == *context).map(|m| page.values.text(&m.definition)).collect();
            cells.push(if meanings.is_empty() { "<span class=\"dim\">―</span>".into() } else { meanings.join("<br>") });
        }
        page.tr(&format!("term-{}", t.term), &format!("用語 {}", t.term), &cells);
    }
    page.table_end();
}
