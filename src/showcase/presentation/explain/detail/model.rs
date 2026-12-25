//! 戦術設計の全文：集約・出来事・方針・値の規約の比較。案件の法則と手本コードも扱う。

use std::collections::{BTreeMap, BTreeSet};

use crate::showcase::domain::materials::{Materials, SourceText};
use crate::showcase::presentation::explain::escape::{code, codes, esc, head_of};
use crate::showcase::presentation::explain::figure::states::state_figure;
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::showcase::presentation::explain::yaml_notes::{NotedFile, inline_notes, notes_html};
use crate::specification::domain::model::{Aggregate, Model, PolicyOrder};
use crate::verdict::domain::decision_point::wording::context_label;

/// files にある戦術設計。
pub fn models(page: &mut PageWriter, given: &Materials, files: &[&SourceText]) {
    let mut written = vec![];
    for d in &given.spec.models {
        let Some(source) = files.iter().find(|file| file.path == d.path) else { continue };
        model(page, given, &d.value, &NotedFile::new(&source.path, &source.text));
        written.push(&d.value);
    }
    compare_values(page, &written);
}

fn model(page: &mut PageWriter, given: &Materials, m: &Model, file: &NotedFile) {
    page.h2(&format!("model-{}", m.context), &format!("{} の戦術設計", context_label(&given.spec, &m.context)));
    page.push(&notes_html(&file.key_notes(&["context"])));
    for (i, a) in m.aggregates.iter().enumerate() {
        aggregate(page, given, &m.context, (i, a), file);
    }
    if !m.events.is_empty() {
        page.h3(&format!("sec-ev-{}", m.context), "出来事（イベント）");
        page.table_head(&["名前", "バージョン", "公開", "項目"]);
        for e in &m.events {
            let fields: Vec<String> = e.fields.iter().map(|f| format!("{}：{}", esc(&f.name), esc(&f.r#type))).collect();
            let cells = [
                code(&e.name),
                if e.version == 0 { "―".into() } else { e.version.to_string() },
                if e.published { "公開する" } else { "しない" }.into(),
                if fields.is_empty() { "―".into() } else { fields.join("<br>") },
            ];
            page.tr(&format!("ev-{}-{}", m.context, e.name), &format!("出来事 {}", e.name), &cells);
        }
        page.table_end();
    }
    if !m.policies.is_empty() {
        page.h3(&format!("sec-pol-{}", m.context), "方針");
        page.table_head(&["ID", "名前", "方針", "順序", "理由"]);
        for (i, p) in m.policies.iter().enumerate() {
            let statement = format!("{}{}", page.values.text(&p.statement), inline_notes(&file.item_notes(&["policies"], i)));
            let cells = [code(&p.id), esc(&p.name), statement, p.order.as_ref().map_or("―".into(), order_text), page.rationale(&p.rationale, &p.basis)];
            page.tr(&format!("pol-{}", p.id), &format!("方針 {} {}", p.id, p.name), &cells);
        }
        page.table_end();
    }
}

fn order_text(order: &PolicyOrder) -> String {
    let sides = [(&order.before, "より前"), (&order.after, "より後")];
    sides.iter().filter(|(names, _)| !names.is_empty()).map(|(names, side)| format!("{} {side}", codes(names))).collect::<Vec<_>>().join("<br>")
}

/// 集約 1 つ。書いてある欄だけを出し、図に描いた状態と遷移は、表に出さない。
fn aggregate(page: &mut PageWriter, given: &Materials, context: &str, (index, a): (usize, &Aggregate), file: &NotedFile) {
    let terms = given.spec.glossary.iter().flat_map(|d| &d.value.terms);
    let name = terms.into_iter().find(|t| t.code_name == a.name).map_or_else(|| a.name.clone(), |t| format!("{}（{}）", t.term, a.name));
    page.h3(&format!("agg-{context}-{}", a.name), &format!("集約 {name}"));
    page.push(&inline_notes(&file.item_notes(&["aggregates"], index)));
    let is_drawn = !a.states.is_empty() && a.commands.iter().any(|c| !c.to.is_empty());
    if is_drawn {
        page.push(&state_figure(given, a));
    }
    let rows = aggregate_rows(page, a, is_drawn);
    page.push(&if rows.is_empty() {
        "<p class=\"dim\">この集約は、ルール（不変条件）だけを書いています（集約ルート・状態・操作は書いていません）。</p>".to_string()
    } else {
        format!("<table class=\"kv\">{rows}</table>")
    });
    if a.invariants.is_empty() {
        return;
    }
    page.table_head(&["不変条件", "ルール", "理由"]);
    for (i, invariant) in a.invariants.iter().enumerate() {
        let notes = file.item_notes(&["aggregates", &index.to_string(), "invariants"], i);
        let cells = [
            code(&invariant.id),
            format!("{}{}", page.values.text(&invariant.statement), inline_notes(&notes)),
            page.rationale(&invariant.rationale, &invariant.basis),
        ];
        page.tr(&format!("inv-{}", invariant.id), &format!("不変条件 {}：{}", invariant.id, head_of(&invariant.statement, 30)), &cells);
    }
    page.table_end();
}

fn aggregate_rows(page: &PageWriter, a: &Aggregate, is_drawn: bool) -> String {
    let list = |names: &[String]| names.iter().map(|name| code(name)).collect::<Vec<_>>().join("・");
    let mut rows = String::new();
    let mut row = |heading: &str, value: String| {
        if !value.is_empty() {
            rows.push_str(&format!("<tr><th>{heading}</th><td>{value}</td></tr>"));
        }
    };
    if !a.root.is_empty() {
        row("集約ルート<div class=\"dim\">この集約の代表になるデータの名前。外からの操作は、必ずこれを通す</div>", page.values.text(&a.root));
    }
    if !is_drawn {
        row("状態", list(&a.states));
    }
    let emits: Vec<String> = a.commands.iter().filter(|c| !c.emits.is_empty()).map(|c| format!("{} → {}", code(&c.name), codes(&c.emits))).collect();
    row("操作 → 出来事<div class=\"dim\">操作をしたときに、ほかの処理へ知らせること</div>", emits.join("<br>"));
    if !is_drawn {
        let moves: Vec<String> = a.commands.iter().filter(|c| !c.to.is_empty()).map(|c| format!("{}：{} → {}", code(&c.name), codes(&c.from), code(&c.to))).collect();
        row("遷移（操作：遷移元 → 遷移先）", moves.join("<br>"));
        row("終端の状態<div class=\"dim\">そこから先へは変わらない状態</div>", list(&a.terminal));
    }
    rows
}

/// 値オブジェクト 1 つの、コンテキスト 1 つでの規約。
struct WrittenValue<'a> {
    name: &'a str,
    context: &'a str,
    convention: &'a BTreeMap<String, String>,
}

impl WrittenValue<'_> {
    fn item(&self, key: &str) -> &str {
        self.convention.get(key).map_or("", String::as_str)
    }
}

/// 2 つ以上のコンテキストにある値の規約を並べ、違う所に色を付ける。
fn compare_values(page: &mut PageWriter, models: &[&Model]) {
    let all: Vec<WrittenValue> = models
        .iter()
        .flat_map(|m| m.value_objects.iter().map(|value| WrittenValue { name: &value.name, context: &m.context, convention: &value.convention }))
        .collect();
    let mut keys: Vec<&str> = vec![];
    for key in all.iter().flat_map(|value| value.convention.keys()) {
        if !keys.contains(&key.as_str()) {
            keys.push(key);
        }
    }
    let mut values: Vec<&WrittenValue> = all.iter().filter(|value| all.iter().filter(|other| other.name == value.name).count() >= 2).collect();
    if values.is_empty() {
        return;
    }
    values.sort_by_key(|value| (value.name, value.context));
    let differs = |value: &WrittenValue, key: &str| values.iter().any(|other| other.name == value.name && other.item(key) != value.item(key));
    let shared: BTreeSet<&str> = values.iter().map(|value| value.name).collect();
    let different: BTreeSet<&str> = values.iter().filter(|value| keys.iter().any(|key| differs(value, key))).map(|value| value.name).collect();
    page.h2("sec-vo-compare", "値の規約の比較");
    page.push("<p class=\"lead2\">値オブジェクトは、業務の値の型（金額・パス・名前など）で、書き方の規約（形式・ハッシュの求め方など）を持ちます。コンテキストをまたいで渡す値の規約が、コンテキストごとに一致しているかを見ます。</p>");
    page.push(&if different.is_empty() {
        format!("<p>2 つ以上のコンテキストにある値 {} 個は、どのコンテキストでも規約が同じです（やり取りで変換しません）。</p><details><summary>値の一覧を開く</summary>", shared.len())
    } else {
        format!(
            "<p class=\"lead2\">2 つ以上のコンテキストにある値 {} 個のうち、コンテキストによって規約が違う {} 個を並べます。違うセルに色を付けています。ほかの値は、どのコンテキストでも規約が同じです。</p>",
            shared.len(),
            different.len()
        )
    });
    page.table_head(&[&["値オブジェクト", "コンテキスト"], keys.as_slice()].concat());
    for value in values.iter().filter(|value| different.is_empty() || different.contains(value.name)) {
        let WrittenValue { name, context, .. } = value;
        let mut cells = vec![format!("<b>{}</b>", esc(name)), esc(context)];
        for key in &keys {
            let cell = page.values.or_dash(value.item(key));
            cells.push(if differs(value, key) { format!("<span class=\"chg\">{cell}</span>") } else { cell });
        }
        page.tr(&format!("vo-{context}-{name}"), &format!("値 {name}（{context}）"), &cells);
    }
    page.table_end();
    if different.is_empty() {
        page.push("</details>");
    }
}

/// この案件だけの法則のファイル。
pub fn laws(page: &mut PageWriter, given: &Materials) {
    let Some(d) = &given.spec.laws else { return };
    page.h2("sec-laws", &format!("この案件だけの法則（{} 件）", d.value.laws.len()));
    page.table_head(&["ID", "法則", "禁じること", "理由", "違反のときの問い"]);
    for l in &d.value.laws {
        let side = |items: &BTreeMap<String, String>| items.iter().map(|(key, value)| format!("{key}={value}")).collect::<Vec<_>>().join(", ");
        let forbidden = l.forbid.as_ref().map(|f| {
            format!("種類 {}<br>主語 {}<br>述語 {}<br>目的語 {}", esc(&f.kind), esc(&side(&f.subject)), esc(&f.predicate), page.values.or_dash(&side(&f.object)))
        });
        let cells = [code(&l.id), page.values.text(&l.title), forbidden.unwrap_or("―".into()), page.values.or_dash(&l.rationale), page.values.or_dash(&l.question)];
        page.tr(&format!("law-{}", l.id), &format!("法則 {}", l.id), &cells);
    }
    page.table_end();
}

/// 手本コードのファイル。
pub fn polestars(page: &mut PageWriter, given: &Materials) {
    let Some(d) = &given.spec.polestars else { return };
    page.h2("sec-polestars", "手本コード（真似てよいコード）");
    page.table_head(&["型", "コード"]);
    for (i, p) in d.value.polestars.iter().enumerate() {
        page.tr(&format!("polestar-{}", i + 1), &format!("手本コード {}", p.pattern), &[esc(&p.pattern), code(&p.path)]);
    }
    page.table_end();
}
