//! 要望のページの折りたたみ「開発者向けの詳しい情報」：仕様の ID・要求・テストの結果・作りながら決めたこと。

use super::stories::{SHOWN_COMMIT, UNCOMMITTED, features_of};
use super::story_page::changes_of;
use crate::confirmation::domain::panel::PANEL_BY;
use crate::showcase::application::viewed_project::{ResultsTime, TestResults};
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::{esc, head_of};
use crate::showcase::presentation::explain::labels::signoff_tag;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::change::Change;
use crate::specification::domain::feature::{Feature, Requirement};
use crate::specification::domain::story::Story;
use crate::specification::domain::story_tree::story_tree;

/// 要求の文を出す長さの上限（字）。
const SHOWN_REQUIREMENT: usize = 120;
/// 日時のうち、分までの長さ。
const TO_MINUTES: usize = 16;
/// 木に出す深さ。機能・変更要求と、要求まで。
const TREE_DEPTH: usize = 2;

pub(super) fn developer_details(given: &Materials, story: &Story, tested: &TestResults) -> String {
    let features = features_of(given, story);
    let mut html = format!(
        "<details class=\"dev\"><summary>開発者向けの詳しい情報</summary><p class=\"mute\">仕様の番号・要求・テストの結果と、作りながら決めたことの記録です。ここでは、要望を「ストーリー」、テストで確認する条件を「受入基準」と呼びます。この要望の番号は {} です。</p>",
        esc(&story.id)
    );
    if !features.is_empty() {
        html.push_str(&totals(given, &features, tested));
    }
    html.extend(features.iter().map(|feature| feature_box(given, feature, tested)));
    html.extend(changes_of(given, story).into_iter().map(|change| change_box(given, change)));
    if !story.questions.is_empty() {
        let rows: String = story.questions.iter().map(|asked| format!("<tr><td>{}</td><td>{}</td></tr>", esc(&asked.q), esc(&asked.a))).collect();
        html.push_str(&format!(
            "<details class=\"box\"><summary><b>作りながら決めたこと（質問と答え {} 件）</b></summary><table><tr><th>質問</th><th>答え</th></tr>{rows}</table></details>",
            story.questions.len()
        ));
    }
    if let Some(tree) = story_tree(&given.spec, &story.id) {
        // コマンドの使い方は、画面で読む人には要らない
        let tree = tree.limited(TREE_DEPTH).to_text().replace("。--depth を増やすと出る", "");
        html.push_str(&format!("<details class=\"box\"><summary><b>ストーリーから機能・要求への関連</b></summary><pre>{}</pre></details>", esc(&tree)));
    }
    html + "</details>"
}

/// 機能と受入基準の件数と、確認の状態。
fn totals(given: &Materials, features: &[&Feature], tested: &TestResults) -> String {
    let when = when_tested(&tested.time);
    format!(
        "<div class=\"box\">機能 {} 件・受入基準 {} 件のうち、テストの受領証で通っているもの {} 件。機能仕様 {}・実装と検証 {}{}</div>",
        features.len(),
        features.iter().map(|feature| feature.acceptance.len()).sum::<usize>(),
        features.iter().map(|feature| passed(feature, tested)).sum::<usize>(),
        signoff_state(given, &BundleName::of_stage(Stage::Feature)),
        signoff_state(given, &BundleName::of_stage(Stage::Verify)),
        if when.is_empty() { String::new() } else { format!("<br><span class=\"mute\">{}</span>", esc(&when)) }
    )
}

/// テストの結果がいつのものか。今のコミットのものなら空。
fn when_tested(time: &ResultsTime) -> String {
    let head = |text: &str, length: usize| text.chars().take(length).collect::<String>();
    match time {
        ResultsTime::Current => String::new(),
        ResultsTime::Uncommitted => UNCOMMITTED.into(),
        ResultsTime::Earlier { commit, at } => format!(
            "今のコミットの受領証が無いので、いちばん新しい受領証（コミット {}・{}）の結果です",
            head(commit, SHOWN_COMMIT),
            head(at, TO_MINUTES)
        ),
        ResultsTime::Never => "テストの受領証がまだありません".into(),
    }
}

/// 確認の状態の札。AI の合議で確認したものは、そのことを添える。
fn signoff_state(given: &Materials, bundle: &BundleName) -> String {
    let is_by_panel = given.is_confirmed(bundle) && given.signoff(bundle).and_then(|signoff| signoff.record.as_ref()).is_some_and(|record| record.by == PANEL_BY);
    signoff_tag(given.signoff_kind(bundle), given.status(bundle)) + if is_by_panel { "（AI の合議）" } else { "" }
}

fn result_of<'a>(tested: &'a TestResults, acceptance: &str) -> &'a str {
    tested.results.get(acceptance).map_or("", String::as_str)
}

fn passed(feature: &Feature, tested: &TestResults) -> usize {
    feature.acceptance.iter().filter(|a| result_of(tested, &a.id) == "pass").count()
}

fn feature_box(given: &Materials, feature: &Feature, tested: &TestResults) -> String {
    let (passed, all) = (passed(feature, tested), feature.acceptance.len());
    let class = if all > 0 && passed == all {
        "ok"
    } else if feature.acceptance.iter().any(|a| result_of(tested, &a.id) == "fail") {
        "bad"
    } else {
        "mute"
    };
    let purpose = if feature.purpose.is_empty() { String::new() } else { format!("<br><span class=\"mute\">何のために：{}</span>", esc(&feature.purpose)) };
    let rows: String = feature.requirements.iter().map(|requirement| requirement_row(given, feature, requirement, tested)).collect();
    format!(
        "<details class=\"box\"><summary><b>{} {}</b>　<span class=\"{class}\">受入基準 {passed} / {all} 通過</span>{purpose}</summary><table><tr><th>要求</th><th>受入基準と結果</th><th>業務の区切り</th></tr>{rows}</table></details>",
        esc(&feature.id),
        esc(&feature.title)
    )
}

fn requirement_row(given: &Materials, feature: &Feature, requirement: &Requirement, tested: &TestResults) -> String {
    let acceptance = feature.acceptance.iter().filter(|a| a.requirement == requirement.id).map(|a| {
        let (class, label) = match result_of(tested, &a.id) {
            "pass" => ("ok", "通過"),
            "fail" => ("bad", "失敗"),
            "" => ("mute", "結果なし"),
            _ => ("mute", "未実行"),
        };
        format!("{} <span class=\"{class}\">{label}</span>", esc(&a.id))
    });
    let context = requirement.touches.as_ref().map_or("", |touches| &touches.context);
    format!(
        "<tr><td><b>{}</b><br>{}</td><td>{}</td><td>{}</td></tr>",
        esc(&requirement.id),
        esc(&head_of(&requirement.ears, SHOWN_REQUIREMENT)),
        acceptance.collect::<Vec<_>>().join("<br>"),
        esc(&context_label(given, context))
    )
}

/// コンテキストの題と名前。
fn context_label(given: &Materials, name: &str) -> String {
    let contexts = given.spec.context_map.iter().flat_map(|map| &map.value.contexts);
    let title = contexts.into_iter().find(|context| context.name == name).map_or("", |context| &context.title);
    if title.is_empty() { name.to_string() } else { format!("{title}（{name}）") }
}

fn change_box(given: &Materials, change: &Change) -> String {
    format!(
        "<h3>変更要求 {} {}</h3><div class=\"box\">{}<br><span class=\"mute\">変える要素：{}</span><br>{}</div>",
        esc(&change.id),
        esc(&change.title),
        esc(&change.rationale),
        esc(&change.affects.join("・")),
        signoff_state(given, &BundleName::of_change(&change.id))
    )
}
