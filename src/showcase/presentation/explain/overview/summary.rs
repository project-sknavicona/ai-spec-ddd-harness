//! 要約：工程成果物の中身を、件数と、違う理由で決めたものの数でまとめる。

use std::collections::BTreeSet;

use crate::showcase::domain::materials::{Materials, StageMaterial, result_of};
use crate::showcase::domain::reasons::{breakdown, is_individual, reasoned_elements};
use crate::showcase::presentation::explain::detail::contracts::ContractSide;
use crate::showcase::presentation::explain::detail::{add_places, detail_page};
use crate::showcase::presentation::explain::escape::{code, codes, esc};
use crate::showcase::presentation::explain::figure::models::models_in;
use crate::showcase::presentation::explain::figure::scope::distinct;
use crate::showcase::presentation::explain::figure::tested::count_results;
use crate::showcase::presentation::explain::labels::{CODE_LAWS, DRIFT_NOTE, layer_label, term_of};
use crate::showcase::presentation::explain::parts::{WHOLE, detail_href};
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::specification::domain::bundle::Stage;
use crate::specification::domain::feature::Feature;
use crate::verdict::domain::decision_point::common_reason::CommonReason;
use crate::verdict::domain::decision_point::wording::{context_label, tolerance_text};

/// 工程成果物の要約。
pub fn summary(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let of_stage = stage.name.stage();
    // 実装と検証の共通の理由は、機能仕様で見たものなので、繰り返さない
    if page.common.is_some() && !matches!(of_stage, Stage::Field | Stage::Verify) {
        page.push("<p class=\"lead2\">表の「違う理由」は、多くの要素に共通の理由（下の囲み）と違う理由で決めた要素の数です。</p>");
    }
    match of_stage {
        Stage::Field => field(page, given),
        Stage::Strategy => strategy(page, given),
        Stage::Model => model(page, given, stage),
        Stage::Feature => {
            purposes(page, given, stage);
            largest_feature(page, given, stage);
        }
        Stage::Verify => {
            tested_features(page, given, stage);
            largest_feature(page, given, stage);
        }
        Stage::Change => change(page, given, stage),
        Stage::Principles => {}
    }
    if let Some(common) = page.common.clone() {
        common_note(page, given, stage, &common);
    }
}

fn labels<'a>(given: &Materials, contexts: impl Iterator<Item = &'a String>, separator: &str) -> String {
    contexts.map(|context| context_label(&given.spec, context)).collect::<Vec<_>>().join(separator)
}

fn features_in<'a>(given: &'a Materials, stage: &StageMaterial) -> Vec<&'a Feature> {
    given.spec.features.iter().filter(|d| stage.has_file(&d.path)).map(|d| &d.value).collect()
}

/// 機能ごとの目的。件数と関わるコンテキストは、図の横に出る。
fn purposes(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let mut features = features_in(given, stage);
    features.sort_by(|a, b| a.id.cmp(&b.id));
    page.h3("sheet-purposes", "機能ごとの目的（何のための機能か）");
    let is_missing = |f: &Feature| f.purpose.trim().is_empty();
    let missing = features.iter().filter(|f| is_missing(f)).count();
    if missing > 0 {
        page.push(&format!("<p class=\"whymiss\">{} 件中 {missing} 件の機能に、目的が書かれていません。</p>", features.len()));
    }
    let item = |f: &&Feature| {
        let purpose = if is_missing(f) { "<span class=\"whymiss\">目的が書かれていません</span>".to_string() } else { page.values.text(&f.purpose) };
        let id = esc(&f.id);
        format!("<li id=\"purpose-{id}\"><span class=\"fpt\"><a href=\"{}\">{id}</a> {}</span><div class=\"fpp\">{purpose}</div></li>", detail_href(&stage.name, &f.id, ""), esc(&f.title))
    };
    let list: String = features.iter().map(item).collect();
    page.push(&format!("<ul class=\"fpl\">{list}</ul>"));
    page.push("<p class=\"lead2\">機能ごとの要求の数と、どのコンテキストに関わるかは、上の図（ユースケース図と濃淡図）にマウスを載せると、図の横に出ます。</p>");
}

/// 機能ごとの件数と、合格の数。すべて合格なら畳む。
fn tested_features(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let features = features_in(given, stage);
    let receipt = stage.receipt();
    let passed = |f: &Feature| receipt.map(|receipt| f.acceptance.iter().filter(|a| result_of(receipt, &a.id) == Some("pass")).count());
    let all_passed = features.iter().all(|f| passed(f) == Some(f.acceptance.len()));
    let is_folded = all_passed && features.iter().any(|f| !f.acceptance.is_empty());
    if is_folded {
        page.push(&format!(
            "<p>{0} 件の機能仕様の受入基準は、すべて合格です。機能ごとの表（機能仕様の要約と同じ表に、合格の数を追加したもの）は畳んであります。</p><details><summary>機能仕様ごとの合否（{0} 件）を開く</summary>",
            features.len()
        ));
    }
    let mut columns = vec!["機能仕様", "要求", "受入基準", "違う理由"];
    if receipt.is_some() {
        columns.push("テスト合格");
    }
    page.table_head(&columns);
    for f in features {
        let individual = f.requirements.iter().filter(|r| is_individual(page.common.as_ref(), &r.rationale)).count();
        let mut cells = vec![
            format!("<a href=\"{}\">{}</a> {}", detail_href(&stage.name, &f.id, ""), esc(&f.id), esc(&f.title)),
            f.requirements.len().to_string(),
            f.acceptance.len().to_string(),
            if individual == 0 { "0".into() } else { format!("<b>{individual}</b>") },
        ];
        cells.extend(passed(f).map(|passed| format!("{passed} / {}", f.acceptance.len())));
        page.tr(&format!("sum-{}", f.id), &format!("要約 {}：{}", f.id, f.title), &cells);
    }
    page.table_end();
    if is_folded {
        page.push("</details>");
    }
}

fn largest_feature(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    if let Some(f) = features_in(given, stage).into_iter().max_by_key(|f| f.requirements.len()) {
        page.push(&format!("<p class=\"lead2\">要求がいちばん多いのは {} {}（要求 {} 件）です。</p>", esc(&f.id), esc(&f.title), f.requirements.len()));
    }
}

/// 不変条件と方針の例。言葉の意味を、この仕様の中身でつかめるようにする。
fn model(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let models = models_in(given, stage);
    let invariant = models.iter().flat_map(|m| m.aggregates.iter().flat_map(move |a| a.invariants.iter().map(move |i| (m, a, i)))).next();
    let policy = models.iter().flat_map(|m| m.policies.iter().map(move |p| (m, p))).next();
    let mut examples = String::new();
    if let Some((m, a, i)) = invariant {
        examples.push_str(&format!("<li>不変条件の例（{}の集約 {}）：{}</li>", esc(&context_label(&given.spec, &m.context)), term_of(given, &a.name), esc(&i.statement)));
    }
    if let Some((m, p)) = policy {
        examples.push_str(&format!("<li>方針の例（{}。{}）：{}</li>", esc(&context_label(&given.spec, &m.context)), esc(&p.name), esc(&p.statement)));
    }
    if !examples.is_empty() {
        page.push(&format!("<ul class=\"examples\">{examples}</ul>"));
    }
}

fn strategy(page: &mut PageWriter, given: &Materials) {
    let map = given.spec.context_map.as_ref().map(|d| &d.value);
    if let Some(map) = map {
        let translations: usize = map.relations.iter().map(|r| r.translations.len()).sum();
        page.push(&format!(
            "<table class=\"kv\"><tr><th>コンテキスト</th><td>{} つ（{}）</td></tr><tr><th>関係</th><td>{} 件</td></tr><tr><th>変換</th><td>{translations} 件{}</td></tr><tr><th>業務の用語</th><td>{} 語</td></tr></table>",
            map.contexts.len(),
            esc(&labels(given, map.contexts.iter().map(|c| &c.name), "、")),
            map.relations.len(),
            if translations == 0 { "（コンテキストをまたいでも、値の書き方を変えない）" } else { "" },
            given.spec.glossary.as_ref().map_or(0, |d| d.value.terms.len())
        ));
    }
    ContractSide::Public.summary(page, given);
    let has_relations = map.is_some_and(|map| !map.relations.is_empty());
    if has_relations {
        page.h3("sheet-relations", "コンテキストどうしの関係");
        page.push("<p class=\"lead2\">矢印は値を渡す向きです。コードの依存は、受け取る側から渡す側へだけ認めます（sdh コマンドが CONTEXT-BOUNDARY で検査する）。両方向に関係がある 2 つのコンテキストは、どちらの向きの依存も認められます。</p><p class=\"lead2\">関係ごとに何を渡すかは、上の図の矢印にマウスを載せると、図の横に出ます。</p>");
    }
    // 関係だけがあるときも、見出しを置く（要判断事項の「概要で見る」の行き先）
    let flows = &given.spec.flows;
    if has_relations || !flows.is_empty() {
        page.h3("sheet-flows", "流れ（コンテキストの間で値が受け渡される順序）");
    }
    if flows.is_empty() {
        return;
    }
    let tolerances: BTreeSet<String> = flows.iter().flat_map(|d| &d.value.end_to_end).map(|p| tolerance_text(p.tolerance)).collect();
    if let (Some(tolerance), 1) = (tolerances.first(), tolerances.len()) {
        page.push(&format!("<p class=\"lead2\">どの流れの通しの約束も、許容差は {} です。{DRIFT_NOTE}</p>", esc(tolerance)));
    }
    page.push("<p class=\"lead2\">流れごとの経路は、上の図の「流れを再生」で、値がやり取りされる順番として見られます。</p>");
}

fn field(page: &mut PageWriter, given: &Materials) {
    let Some(d) = &given.spec.field else { return };
    let f = &d.value;
    let read = f.code.clone().unwrap_or_default();
    let layers = distinct(read.contexts.iter().map(|m| m.layer.as_str()));
    let layer_labels: Vec<String> = layers.iter().map(|layer| layer_label(layer)).collect();
    let readers: Vec<String> = read.readers.iter().map(|r| format!("{}（{}）", r.lang, if r.by == "telescope" { "sdh コマンドが読む" } else { "AI が読む" })).collect();
    page.push(&format!(
        "<table class=\"kv\"><tr><th>検査するコンテキスト</th><td>{} つ（{}）</td></tr><tr><th>検査するフォルダー</th><td>{}</td></tr><tr><th>層（コードを役割で分けたもの）</th><td>{} つ（{}）</td></tr><tr><th>読み方</th><td>{}</td></tr><tr><th>検査しないもの（検査対象外）</th><td>{} 件</td></tr></table>",
        f.contexts.len(),
        esc(&labels(given, f.contexts.iter(), "、")),
        codes(&read.include),
        layers.len(),
        esc(&layer_labels.join("、")),
        esc(&readers.join("、")),
        f.out_of_field.len()
    ));
    ContractSide::Used.summary(page, given);
    if f.laws.iter().any(|law| law.starts_with("builtin/")) {
        let items: String = CODE_LAWS.iter().map(|(id, meaning)| format!("<li>{}：{}</li>", esc(meaning), code(id))).collect();
        page.push(&format!("<p class=\"lead2\">sdh コマンドがコードで検査すること（組み込みの法則のうち、主なもの）：</p><ul class=\"examples\">{items}</ul>"));
    }
}

/// 変更要求は小さいので、本文をそのまま載せる。
fn change(page: &mut PageWriter, given: &Materials, stage: &StageMaterial) {
    let detail = detail_page(given, stage, WHOLE);
    if let Some((_, rest)) = detail.html.split_once("</h1>")
        && let Some((body, _)) = rest.split_once("<footer>")
    {
        page.push(body);
    }
    add_places(&mut page.places, detail.places);
}

/// 共通の理由と、その理由で決めた要素の内訳。この工程で決める種類だけを数える。
fn common_note(page: &mut PageWriter, given: &Materials, stage: &StageMaterial, common: &CommonReason) {
    let own_kinds: &[&str] = match stage.name.stage() {
        Stage::Model => &["不変条件", "方針"],
        Stage::Feature | Stage::Verify => &["要求"],
        Stage::Field | Stage::Strategy | Stage::Change => &["通しの約束", "変換"],
        Stage::Principles => &[],
    };
    let mut elements = reasoned_elements(&given.spec, &stage.files);
    elements.retain(|element| own_kinds.contains(&element.kind));
    let mut note = format!(
        "<b>共通の理由</b>：多くの要素（要求・不変条件・方針・通しの約束など、ID を持つルール）は、同じ理由「{}」で決めています。内訳は {}。1 件ずつの内容は全文で読めます。表の「違う理由」は、この理由と違う理由で決めた要素の数です。",
        esc(common.as_str()),
        esc(&breakdown(&elements, common))
    );
    if let Some(receipt) = stage.receipt() {
        let counts = count_results(given, receipt);
        note.push_str(&format!(
            "要求の振る舞いは、受入基準のテスト（{} 件中 {} 件合格）で確認しています。受入基準の無い要求は、テストでは確認していません。",
            counts.all, counts.passed
        ));
    }
    let id = page.id("common-rationale", "共通の理由");
    page.push(&format!("<div class=\"note\"{id}>{note}</div>"));
}
