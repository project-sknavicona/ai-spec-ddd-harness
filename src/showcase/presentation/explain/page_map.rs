//! 資料の案内のページ：どこに行けば、何が見られるか。

use super::detail::contracts::ContractSide;
use super::escape::{esc, head_of};
use super::frame::{Here, navigation, solo_page};
use super::labels::{bundle_title, purpose};
use super::parts::{MAIN, detail_href, detail_parts, overview_href, raw_href, sheet_href};
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::specification::domain::bundle::{BundleName, Stage};

/// 設計資料の種類。名前、いつ見るか、何が書いてあるか、URL（工程ごとにあるものは空）。
const DOCUMENTS: [(&str, &str, &str, &str); 4] = [
    ("仕様の全体像", "最初のページ", "このシステムの目的と背景、全体の図（システム関連図・ユースケース図）、工程の一覧と、それぞれの審査・承認の状態。", "/"),
    ("概要", "工程ごと・内容を知りたいとき", "その工程で<b>決まっていること</b>。動く図（マウスを載せると説明が出る）と要約。決めることは書きません。", ""),
    ("全文", "細部を確認するとき", "要求・不変条件・関係などを 1 件ずつ、全部。概要の「全文」から開きます。", ""),
    ("原文", "書かれたとおりに見たいとき", "仕様の YAML のファイルそのもの。", ""),
];

/// 全文のページへのリンクの、題名の字数。
const TITLE_CHARS: usize = 26;

/// 資料の案内のページ。
pub fn map_page(given: &Materials) -> String {
    let rows: String = given.stages.iter().map(|stage| stage_row(given, stage)).collect();
    let body = format!(
        "{}<h1>資料の案内<span class=\"sub\">どこに行けば、何が見られるか</span></h1>{}<h2 id=\"map-tasks\">やりたいことから探す</h2><ul class=\"mtasks\">{}</ul>\
<h2 id=\"map-stages\">工程ごとのページ一覧</h2><p class=\"lead2\">行が工程、列が資料の種類です。全文は、ページが分かれている所を全部並べています。</p><div class=\"scroll\"><table class=\"mstages\"><thead><tr><th>工程</th><th>人が決めること</th><th>概要（決まっていること・図）</th><th>全文</th><th>原文</th></tr></thead><tbody>{rows}</tbody></table></div>\
<h2 id=\"map-other\">そのほか</h2><ul><li><a href=\"/v/\">AI の目視の結果</a>：sdh コマンドが読めない言語のファイルを、AI が読んで記録したもの</li><li>設計判断の記録（ADR）：本文の中の ADR- の番号から開きます</li></ul>",
        navigation(None, Here::Map),
        document_kinds(),
        tasks(given)
    );
    solo_page("資料の案内", &body)
}

fn document_kinds() -> String {
    let card = |(i, (name, when, what, href)): (usize, &(&str, &str, &str, &str))| {
        let link = if href.is_empty() { String::new() } else { format!("<a href=\"{href}\">開く</a>") };
        format!("<div class=\"mkind\"><div class=\"mkn\"><b>{}</b> {name}</div><div class=\"mkw\">{when}</div><p>{what}</p>{link}</div>", i + 1)
    };
    let cards: Vec<String> = DOCUMENTS.iter().enumerate().map(card).collect();
    format!(
        "<h2 id=\"map-kinds\">資料の種類と、読む順</h2><p class=\"lead2\">設計資料は、左から順に、広い所から細かい所へ進みます。審査・承認で決めることは、別の資料の要判断事項の一覧にまとめています。</p><div class=\"mkinds\">{}</div>\
<div class=\"mkinds\"><div class=\"mkind jdoc\"><div class=\"mkn\"><b>別</b> 要判断事項の一覧（設計資料とは別の資料）</div><div class=\"mkw\">審査や承認のとき</div><p>審査・承認で人が<b>決めないといけないこと</b>だけを、全工程で 1 つにまとめたもの。決めることごとに、関わる概要の場所へのリンクがあります。</p><a href=\"/j/\">開く</a></div></div>",
        cards.join("<span class=\"mkar\" aria-hidden=\"true\">→</span>")
    )
}

/// やりたいことと、その行き先。仕様に無いものへの行き先は出さない。
fn tasks(given: &Materials) -> String {
    let spec = &given.spec;
    let has_contracts = |side: ContractSide| side.cards(given).is_some_and(|cards| !cards.is_empty());
    let has_states = spec.models.iter().flat_map(|d| &d.value.aggregates).any(|a| !a.states.is_empty());
    let first_flow = spec.flows.first().map(|d| format!("/s/strategy#k=flow:{}", d.value.id));
    let shown = |is_shown: bool, href: &str| is_shown.then(|| href.to_string());
    let tasks = [
        ("このシステムが<b>何のために</b>あり、<b>なぜ作ったか</b>を知りたい", shown(true, "/#system")),
        ("業務の<b>コンテキスト</b>と、コンテキストどうしの<b>関係</b>を図で見たい", shown(spec.context_map.is_some(), "/s/strategy#design-point")),
        ("このシステムが<b>外部に何を公開しているか</b>（コマンド・API など）を知りたい", shown(has_contracts(ContractSide::Public), "/s/strategy#sheet-public")),
        ("<b>外部のどの API やサービスを使っているか</b>を知りたい", shown(has_contracts(ContractSide::Used), "/s/field#sheet-uses")),
        ("値がコンテキストからコンテキストへ<b>やり取りされる順番</b>を、再生して見たい", first_flow),
        ("<b>機能の一覧</b>と、それぞれ<b>何のための機能か</b>を見たい", shown(!spec.features.is_empty(), "/s/feature#sheet-purposes")),
        ("業務のまとまり（集約）の<b>状態を、自分で動かして</b>確認したい", shown(has_states, &detail_href(&BundleName::of_stage(Stage::Model), MAIN, ""))),
        ("テストに<b>合格した証拠</b>を見たい", shown(given.stages.iter().any(|stage| stage.name.stage() == Stage::Verify), "/s/verify")),
        ("審査・承認で、<b>自分が決めること</b>を知りたい", shown(true, "/#how")),
    ];
    let link = |(task, href): (&str, Option<String>)| Some(format!("<li><span class=\"mq\">{task}</span><a href=\"{}\">ここへ</a></li>", href?));
    let links: String = tasks.into_iter().filter_map(link).collect();
    links + "<li><span class=\"mq\">用語の<b>意味</b>を知りたい</span><span class=\"dim\">どのページでも、点線の下線の付いた用語にマウスを載せると、意味が出ます</span></li>"
}

fn stage_row(given: &Materials, stage: &StageMaterial) -> String {
    let name = &stage.name;
    let sheet = sheet_href(name);
    let overview = overview_href(name);
    // 変更要求には、概要が無い
    let (contents, overview) = if name.stage() == Stage::Change {
        (&sheet, "<span class=\"dim\">―</span>".to_string())
    } else {
        (&overview, format!("<a href=\"{overview}\">概要</a>"))
    };
    // 決め終えた工程は、一覧から項目を除いているので、数えない
    let points = if given.is_confirmed(name) { "決め終えた記録を見る".to_string() } else { format!("決めること {} 件", stage.points.len()) };
    let parts: Vec<String> =
        detail_parts(given, stage).iter().map(|part| format!("<a href=\"{}\">{}</a>", detail_href(name, &part.key, ""), esc(&head_of(&part.title, TITLE_CHARS)))).collect();
    format!(
        "<tr><th><a href=\"{contents}\">{}</a><div class=\"dim\">{}</div></th><td><a href=\"{sheet}\">{points}</a></td><td>{overview}</td><td class=\"mparts\">{}</td><td><a href=\"{}\">原文</a><div class=\"dim\">ファイル {} 件</div></td></tr>",
        esc(&bundle_title(name)),
        esc(purpose(name.stage())),
        parts.join("<br>"),
        raw_href(name),
        stage.files.len()
    )
}
