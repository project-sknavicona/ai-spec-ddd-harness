//! 仕様の全体像のページ：製品の目的と図、作業の流れ、工程成果物ごとの状態と資料へのリンク。

use super::completion::completion_box;
use super::amount::{all_chars, grouped, visible_chars};
use super::escape::{code, esc};
use super::figure::system::system_overview;
use super::frame::{Here, navigation, solo_page};
use super::labels::{bundle_title, purpose, signoff_tag, stage_title};
use super::multiline::MultilineValues;
use super::overview::why_box;
use super::parts::{overview_href, sheet_href};
use super::workflow::workflow_figure;
use super::writer::Rendered;
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

/// 表の 1 行。工程成果物 1 つの、状態と、次にすること。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRow {
    pub bundle: BundleName,
    pub signoff: SignoffKind,
    pub status: SignoffStatus,
    /// 決めることの数。決め終えた工程では None
    pub points: Option<usize>,
    /// 前回の記録から変わった要素の数
    pub changed: usize,
    /// 要判断事項の一覧を読む量（字）と、畳みをすべて開いたときの量
    pub chars: Option<(usize, usize)>,
    /// 次にすること
    pub next: String,
}

impl IndexRow {
    /// 工程成果物の行。sheet は、その要判断事項の一覧のページ（作れなければ None）。
    pub fn new(given: &Materials, bundle: &BundleName, sheet: Option<&Rendered>) -> IndexRow {
        let status = given.status(bundle);
        let is_confirmed = status == SignoffStatus::Valid;
        let changed = sheet.and_then(|sheet| sheet.changes).map_or(0, |(added, changed, removed)| added + changed + removed);
        let chars = sheet.map(|sheet| (sheet.chars, sheet.chars + all_chars(&sheet.html).saturating_sub(visible_chars(&sheet.html))));
        IndexRow {
            bundle: bundle.clone(),
            signoff: given.signoff_kind(bundle),
            status,
            points: given.stage(bundle).map(|stage| stage.points.len()).filter(|_| !is_confirmed),
            changed,
            // 決め終えた工程は、一覧から項目を除くので、読む量も出さない。変更要求は、ページが残る
            chars: chars.filter(|_| !is_confirmed || bundle.stage() == Stage::Change),
            next: next_action(given, bundle, changed),
        }
    }
}

/// 次にすること。
fn next_action(given: &Materials, bundle: &BundleName, changed: usize) -> String {
    let signoff = given.signoff_kind(bundle);
    let how = signoff.text();
    let who = match signoff {
        SignoffKind::Examination => "書いた人がしてよい",
        SignoffKind::Approval => "書いた人以外がする",
    };
    let waiting = bundle.previous().filter(|previous| !given.is_confirmed(previous));
    match (given.status(bundle), waiting) {
        (SignoffStatus::Valid, _) => "なし".into(),
        (_, Some(previous)) => format!(
            "前の工程（{}）が有効になるのを待つ（担当が別の人なら、その人に先に頼む）。右の「決めること」は、今から読んでよい",
            bundle_title(&previous)
        ),
        _ if given.delegated && (given.completion.own.is_some() || given.completion.has_principles_to_examine) => format!("AI の合議で{how}する（人が AI に任せている）"),
        _ if given.delegated => format!("AI の合議で{how}する（人が AI に任せている。人がすることは無い）"),
        (SignoffStatus::Stale, _) if changed > 0 => format!("要判断事項の一覧の「前回から変わったもの」{changed} 件を確認して、{how}し直す（{who}）"),
        (SignoffStatus::Stale, _) => format!("右の「決めること」を読んで、{how}し直す（{who}）"),
        (SignoffStatus::Missing, _) => format!("右の「決めること」を読んで{how}する（{who}）"),
    }
}

/// いつの仕様か。分からないものは空。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// 作った日時
    pub at: String,
    /// 今のコミットの短い ID と、ブランチ
    pub commit: String,
    pub branch: String,
    /// 仕様に、コミットしていない変更があるか
    pub dirty: bool,
    /// 今のコミットのテストの受領証があるか
    pub tested: bool,
}

/// 確認の方法と状態の、用語の説明。
const LEGEND: &str = "<ul class=\"legend\">\
<li><b>審査</b>：書いた人も含めて人が確認し、次の工程へ進めてよいと記録すること（検査範囲・戦略設計）。<b>承認</b>：原則として書いた人以外が確認して記録すること（戦術設計から後）。</li>\
<li><span class=\"sg valid\">✓ 審査済み</span> <span class=\"sg valid\">✓ 承認済み</span>：記録した後に、内容が変わっていない（有効）。<br><span class=\"sg stale\">！ 再審査が必要</span> <span class=\"sg stale\">！ 再承認が必要</span>：記録した後に内容が変わったか、前の工程の確認が済んでいない（失効）。要判断事項の一覧の「前回から変わったもの」を確認して、記録し直す。<br><span class=\"sg none\">○ 未審査</span> <span class=\"sg none\">○ 未承認</span>：まだ記録が無い。</li>\
<li>下の表の上の行から順に進めます（前の工程が、後の工程の前提になるため）。工程成果物の名前を押すと、決まっている内容（概要）が開きます。「人が決めること」の件数を押すと、その工程の要判断事項が開きます。字数は、その要判断事項を読む量です。</li>\
</ul>";

/// 1 件も無くても、行を出す工程。流れの図と表を食い違わせないため。
const ALWAYS_SHOWN: [Stage; 3] = [Stage::Feature, Stage::Verify, Stage::Change];

/// 仕様の全体像のページ。
pub fn index_page(given: &Materials, rows: &[IndexRow], at: &Snapshot) -> String {
    let missing = ALWAYS_SHOWN.iter().filter(|stage| rows.iter().all(|row| row.bundle.stage() != **stage));
    let missing: String = missing
        .map(|stage| {
            format!("<tr><td>{}</td><td>{}</td><td colspan=\"3\"><span class=\"dim\">まだありません</span></td></tr>", stage_title(*stage), esc(purpose(*stage)))
        })
        .collect();
    let body = format!(
        "{}<h1>仕様の全体像</h1>{}{}{}<p class=\"lead2\">仕様は、いくつかの部分に分けて、部分ごとに人が内容を確認して記録します（審査・承認。下の説明を参照）。この部分を「工程成果物」と呼びます。</p>{}\
{LEGEND}<p class=\"lead2\">資料は 2 つに分かれています。<b>要判断事項の一覧</b>は、審査・承認で人が決めることだけを、全工程で 1 つにまとめた資料です（<a href=\"/j/\">要判断事項の一覧を開く</a>）。<b>設計資料</b>（概要・全文・原文）は、工程ごとに、決まっていることを書いた資料です。どの資料で何が見られるかは、<a href=\"/m/\">資料の案内</a>にまとめています。</p>\
<div class=\"scroll\"><table class=\"idx\"><thead><tr><th>工程成果物</th><th>内容</th><th>審査・承認</th><th>次にすること</th><th>人が決めること</th></tr></thead><tbody>{}{missing}</tbody></table></div>",
        navigation(None, Here::Index),
        completion_box(&given.completion),
        facts(given, at),
        product(given),
        workflow_figure(rows, at.tested),
        rows.iter().map(table_row).collect::<String>()
    );
    solo_page("仕様の全体像", &body)
}

/// どの案件の、いつの仕様か。
fn facts(given: &Materials, at: &Snapshot) -> String {
    let mut facts = vec![];
    if let Some(name) = given.system_name() {
        facts.push(format!("案件 <b>{}</b>", esc(name)));
    }
    if !at.commit.is_empty() {
        let branch = if at.branch.is_empty() { String::new() } else { format!("（{}）", esc(&at.branch)) };
        let dirty = if at.dirty { "<span class=\"res na\">仕様にコミットしていない変更あり</span>" } else { "" };
        facts.push(format!("コミット {}{branch}{dirty}", code(&at.commit)));
    }
    if !at.at.is_empty() {
        facts.push(format!("作成 {}", esc(&at.at)));
    }
    if facts.is_empty() { String::new() } else { format!("<p class=\"facts\">{}</p>", facts.join("　")) }
}

/// 製品の目的と、全体の図。
fn product(given: &Materials) -> String {
    let map = given.spec.context_map.as_ref().map(|d| &d.value);
    let contexts: Vec<&str> = map.iter().flat_map(|map| &map.contexts).map(|c| if c.title.is_empty() { c.name.as_str() } else { &c.title }).collect();
    let has_purpose = map.is_some_and(|map| !map.purpose.trim().is_empty());
    if given.spec.features.is_empty() && contexts.is_empty() && !has_purpose {
        return String::new();
    }
    let mut html = format!("<h2 id=\"system\">このシステムでできること</h2>{}", why_box(given, &MultilineValues::default(), true));
    if !contexts.is_empty() {
        html.push_str(&format!("<p>業務を {} つに区切って作っています：{}。</p>", contexts.len(), esc(&contexts.join("・"))));
    }
    let overview = system_overview(given);
    if overview.is_empty() && !given.spec.features.is_empty() {
        let mut features: Vec<(&str, &str)> = given.spec.features.iter().map(|d| (d.value.id.as_str(), d.value.title.as_str())).collect();
        features.sort_unstable();
        let list: String = features.iter().map(|(id, title)| format!("<li>{}（{}）</li>", esc(title), esc(id))).collect();
        html.push_str(&format!("<p>機能は {} 件です（機能仕様の題名）。</p><ul class=\"cols\">{list}</ul>", features.len()));
    }
    html + &overview + "<h2 id=\"how\">作業の流れと、いまの位置</h2>"
}

fn table_row(row: &IndexRow) -> String {
    let points = match row.points {
        Some(0) => "決めることはありません".to_string(),
        Some(count) => format!("決めること {count} 件"),
        None if row.status == SignoffStatus::Valid => "決め終えた記録を見る".to_string(),
        None => "内容を見る".to_string(),
    };
    let amount = match row.chars {
        Some((chars, all)) if all > chars => format!("<div class=\"dim\">読む量 {} 字（折りたたみも開くと {} 字）</div>", grouped(chars), grouped(all)),
        Some((chars, _)) => format!("<div class=\"dim\">読む量 {} 字</div>", grouped(chars)),
        None => String::new(),
    };
    let changed = if row.changed > 0 { format!("<div class=\"dim\">前回から変わった要素 {} 件</div>", row.changed) } else { String::new() };
    let sheet = sheet_href(&row.bundle);
    // 変更要求には概要が無いので、変更の内容のページへ移る
    let contents = if row.bundle.stage() == Stage::Change { sheet.clone() } else { overview_href(&row.bundle) };
    format!(
        "<tr><td><a href=\"{contents}\">{}</a></td><td>{}</td><td>{}{changed}</td><td>{}</td><td><a href=\"{sheet}\">{points}</a>{amount}</td></tr>",
        esc(&bundle_title(&row.bundle)),
        esc(purpose(row.bundle.stage())),
        signoff_tag(row.signoff, row.status),
        esc(&row.next)
    )
}
