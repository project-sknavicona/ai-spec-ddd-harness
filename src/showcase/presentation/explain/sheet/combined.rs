//! 全工程の要判断事項を 1 つにまとめたページ。工程ごとの一覧の本文を取り出して並べる。

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::question::resolutions_file;
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::presentation::explain::completion::completion_box;
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::frame::{ContentsPage, Here, navigation};
use crate::showcase::presentation::explain::labels::{bundle_title, signoff_tag};
use crate::showcase::presentation::explain::parts::overview_href;
use crate::specification::domain::record_place::{APPROVALS_DIR, EXAMINATIONS_DIR};
use crate::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

/// 済んだ工程の中の場所を指すリンクで開いたとき、その工程の見出しへ移る。
const DONE_JS: &str = include_str!("../done.js");

/// まとめた一覧。pages は、並べる工程と、その要判断事項の一覧の HTML。工程の中の場所の id は、頭に工程の名前を付けて分ける。
pub fn combined_sheet(given: &Materials, pages: &[(&StageMaterial, String)]) -> String {
    let (mut contents, mut stages, mut sections) = (String::new(), String::new(), String::new());
    let (mut left, mut settled) = (0, 0);
    let completion = completion_box(&given.completion);
    for (stage, page) in pages {
        let id = esc(&stage.name.to_string());
        let title = esc(&bundle_title(&stage.name));
        let count = stage.points.len();
        let status = given.status(&stage.name);
        let tag = signoff_tag(given.signoff_kind(&stage.name), status);
        // 決め終えた工程の項目は出さない。失効した工程は決め直すので、全部出す
        if status == SignoffStatus::Valid {
            settled += count;
            contents.push_str(&format!("<li><a href=\"#{id}\">{title}（済み）</a></li>"));
            stages.push_str(&format!("<a class=\"st ok\" href=\"#{id}\">{title}{tag}</a>"));
            sections.push_str(&format!("<section class=\"jsec done\" id=\"{id}\"><div class=\"jsec-h\">{tag}</div><h2>{title}</h2>{}</section>", settled_note(given, stage)));
            continue;
        }
        left += count;
        // 承諾の案内は、先頭に 1 回だけ出す
        let page = if completion.is_empty() { page.clone() } else { page.replace(&completion, "") };
        let class = if status == SignoffStatus::Stale { "stale" } else { "none" };
        contents.push_str(&format!("<li><a href=\"#{id}\">{title}（{count} 件）</a></li>"));
        stages.push_str(&format!("<a class=\"st {class}\" href=\"#{id}\">{title}{tag}<span class=\"st-w\">決めること {count} 件</span></a>"));
        sections.push_str(&format!("<section class=\"jsec\" id=\"{id}\"><div class=\"jsec-h\">{tag}</div>{}</section>", section_of(&stage.name.to_string(), &page)));
    }
    let settled = if settled > 0 { format!("。審査・承認が済んだ工程の {settled} 件は除いています") } else { String::new() };
    let body = format!(
        "{}<h1 id=\"top\">要判断事項の一覧<span class=\"sub\">審査・承認で、人が決めること（全工程）</span></h1>{}<p class=\"lead2\">工程ごとに、sdh コマンドの規則が見つけた「人が決めること」だけを並べています（全部で {left} 件{settled}）。決まっていること（設計の内容）は、別の資料の設計資料にあります。工程は前から順に記録します。</p><div class=\"stages\">{stages}</div>{sections}",
        navigation(None, Here::Sheet),
        completion
    );
    ContentsPage { title: "要判断事項の一覧", contents_title: "工程", contents: &contents, body: &body, footer: "sdh が YAML と記録から機械的に作成", script: DONE_JS }.html()
}

/// 確認が済んだ工程の、いつ誰が確認したかと、記録の場所。
fn settled_note(given: &Materials, stage: &StageMaterial) -> String {
    let signoff = given.signoff_kind(&stage.name);
    let (kind, dir) = match signoff {
        SignoffKind::Examination => (signoff.text(), EXAMINATIONS_DIR),
        SignoffKind::Approval => (signoff.text(), APPROVALS_DIR),
    };
    let record = given.signoff(&stage.name).and_then(|signoff| signoff.record.as_ref());
    let when = record.map(|record| {
        let day: String = record.at.chars().take(10).collect();
        if record.by.is_empty() { day } else { format!("{day}・{}", record.by) }
    });
    format!(
        "<p class=\"jdone\">この工程は{kind}が済んでいます{}。決めたこと（{} 件）は、この要判断事項の一覧から除きました。{kind}の記録は <code>{}</code>、項目ごとの対処の記録は <code>{}</code> にあります。決まっている内容は<a href=\"{}\">概要</a>にあります。仕様が変わって{kind}が失効すると、ここにまた出ます（前と同じ項目には、前の対処を添えます）。</p>",
        when.filter(|when| !when.is_empty()).map(|when| format!("（{}）", esc(&when))).unwrap_or_default(),
        stage.points.len(),
        esc(&stage.name.record_file(dir)),
        esc(&resolutions_file(stage)),
        overview_href(&stage.name)
    )
}

/// 工程 1 つの一覧の本文を、まとめた一覧の節に直す。
fn section_of(name: &str, page: &str) -> String {
    static NAVIGATION: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?s)<nav class="gnav".*?</nav>"#));
    static ID: LazyLock<Regex> = LazyLock::new(|| pattern(r#" id="([^"]+)""#));
    static HREF: LazyLock<Regex> = LazyLock::new(|| pattern(r##"href="#([^"]+)""##));
    let start = page.find("<main>").map_or(0, |at| at + "<main>".len());
    let end = page.find("<footer>").unwrap_or(page.len());
    let mut section = NAVIGATION.replace_all(&page[start..end], "").into_owned();
    let replaced = [
        // 知らせの中の、最初のページへのリンクは要らない。知らせが空になれば、知らせも除く
        ("<a href=\"/\">← 仕様の全体像</a>　", ""),
        ("<a href=\"/\">← 仕様の全体像</a>", ""),
        ("<div class=\"notice\"></div>", ""),
        ("<p class=\"amount\">このページ：", "<p class=\"amount\">この工程の部分："),
        // 見出しを 1 段ずつ下げる。深いものから変えて、2 回下げないようにする
        ("<h3", "<h4"),
        ("</h3>", "</h4>"),
        ("<h2", "<h3"),
        ("</h2>", "</h3>"),
        ("<h1", "<h2"),
        ("</h1>", "</h2>"),
    ];
    for (from, to) in replaced {
        section = section.replace(from, to);
    }
    let section = ID.replace_all(&section, |found: &Captures| format!(" id=\"{name}--{}\"", &found[1]));
    let own_place = |found: &Captures| if found[1].starts_with("k=") { found[0].to_string() } else { format!("href=\"#{name}--{}\"", &found[1]) };
    HREF.replace_all(&section, own_place).into_owned()
}

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("一覧をまとめる正規表現は正しい")
}
