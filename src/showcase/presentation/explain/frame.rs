//! どのページにもある枠：見た目・目次・上の案内・知らせ。

use super::escape::{esc, url_path};
use super::figure::{FIGURE_CSS, FIGURE_JS};
use super::labels::{bundle_title, stage_title};
use super::parts::{overview_href, raw_href, sheet_href};
use super::search::search_box;
use crate::specification::domain::bundle::{BundleName, Stage};

/// ページの見た目。
pub const PAGE_CSS: &str = include_str!("page.css");
/// リンクの先が畳んだ囲みの中にあれば、開いてから移る。
const OPEN_JS: &str = include_str!("open.js");

const HEAD: &str = "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">";

/// 目次のあるページ。中身は、エスケープした HTML で受け取る。
pub struct ContentsPage<'a> {
    pub title: &'a str,
    /// 目次の見出し
    pub contents_title: &'a str,
    pub contents: &'a str,
    pub body: &'a str,
    pub footer: &'a str,
    /// このページだけの動き
    pub script: &'a str,
}

impl ContentsPage<'_> {
    pub fn html(&self) -> String {
        let ContentsPage { title, contents_title, contents, body, footer, script } = self;
        format!(
            "{HEAD}<title>{title}</title><style>{PAGE_CSS}{FIGURE_CSS}</style></head><body><div class=\"layout\"><nav class=\"toc\"><div class=\"tt\">{contents_title}</div><ol>{contents}</ol></nav><main>{body}\
<footer>{footer}</footer></main></div><script>{OPEN_JS}{FIGURE_JS}{script}</script></body></html>\n"
        )
    }
}

/// 目次の無いページ。
pub fn solo_page(title: &str, body: &str) -> String {
    format!(
        "{HEAD}<title>{}</title><style>{PAGE_CSS}{FIGURE_CSS}td.bad{{color:var(--bad,#c0392b);font-weight:600}}</style></head><body><main class=\"solo\">{body}<footer>sdh explain</footer></main><script>{FIGURE_JS}</script></body></html>\n",
        esc(title)
    )
}

/// ページの先頭に知らせを差し込む。notice は HTML。
pub fn with_notice(page: &str, notice: &str) -> String {
    let main = page.find("<main").and_then(|at| page[at..].find('>').map(|end| at + end + 1));
    let Some(at) = main else { return page.to_string() };
    format!("{}<div class=\"notice\">{notice}</div>{}", &page[..at], &page[at..])
}

/// 工程ごとの要判断事項の一覧へのリンクを、全工程を 1 つにまとめた一覧の中の場所へ変える。変更要求のページは変えない。
pub fn link_to_combined_sheet(html: &str, bundles: &[BundleName]) -> String {
    bundles.iter().filter(|name| name.stage() != Stage::Change).fold(html.to_string(), |html, name| {
        let href = sheet_href(name);
        html.replace(&format!("href=\"{href}#"), &format!("href=\"/j/#{name}--")).replace(&format!("href=\"{href}\""), &format!("href=\"/j/#{name}\""))
    })
}

/// 今いるページの種類。
#[derive(Clone, Copy)]
pub enum Here<'a> {
    Index,
    Map,
    Sheet,
    Overview,
    /// 全文。値はページの題名
    Detail(&'a str),
    Raw,
    Checks,
    Other(&'a str),
}

/// 案内に並べる工程。
const SHOWN_STAGES: [Stage; 5] = [Stage::Field, Stage::Strategy, Stage::Model, Stage::Feature, Stage::Verify];

/// ページの上の案内：今いる場所、工程の切り替え、同じ工程の資料の切り替え、検索。
pub fn navigation(bundle: Option<&BundleName>, here: Here) -> String {
    let is_change = bundle.is_some_and(|name| name.stage() == Stage::Change);
    let in_sheet = matches!(here, Here::Sheet) && !is_change;
    let sheet = bundle.filter(|_| !is_change).map_or_else(|| "/j/".to_string(), sheet_href);
    format!(
        "<nav class=\"gnav\" aria-label=\"資料の中の位置\"><div class=\"gtop\"><span class=\"gcrumb\">{}</span><span class=\"gdocs\">{}<a class=\"gdoc{}\" href=\"{sheet}\">要判断事項の一覧</a><a class=\"gmap{}\" href=\"/m/\">資料の案内</a></span></div><div class=\"gstages\" aria-label=\"工程\">{}</div>{}</nav>",
        crumbs(bundle, here, is_change),
        search_box(),
        if in_sheet { " on" } else { "" },
        if matches!(here, Here::Map) { " on" } else { "" },
        stage_links(bundle, here),
        bundle.map(|name| document_links(name, here, is_change)).unwrap_or_default(),
    )
}

/// 今いる場所。
fn crumbs(bundle: Option<&BundleName>, here: Here, is_change: bool) -> String {
    let mut crumbs = String::from("<a href=\"/\">仕様の全体像</a>");
    if matches!(here, Here::Sheet) && !is_change {
        return crumbs + " › <b>要判断事項の一覧</b>";
    }
    if let Some(name) = bundle {
        crumbs.push_str(&format!(" › <b>{}</b>", esc(&bundle_title(name))));
    }
    let document = match here {
        Here::Index => "",
        Here::Map => "資料の案内",
        Here::Sheet => "変更の内容",
        Here::Overview => "概要（決まっていること）",
        Here::Detail(_) => "全文",
        Here::Raw => "原文",
        Here::Checks => "要チェック項目",
        Here::Other(title) => title,
    };
    if !document.is_empty() {
        crumbs.push_str(&format!(" › {}", esc(document)));
    }
    if let Here::Detail(title) = here {
        crumbs.push_str(&format!(" › {}", esc(title)));
    }
    crumbs
}

/// 工程の切り替え。今と同じ種類の資料へ移る。
fn stage_links(bundle: Option<&BundleName>, here: Here) -> String {
    let links = SHOWN_STAGES.map(|stage| {
        let name = BundleName::of_stage(stage);
        let href = match here {
            Here::Sheet | Here::Checks => sheet_href(&name),
            Here::Raw => raw_href(&name),
            _ => overview_href(&name),
        };
        let (on, current) = if bundle == Some(&name) { (" on", " aria-current=\"page\"") } else { ("", "") };
        format!("<a class=\"gst{on}\" href=\"{href}\"{current}>{}</a>", stage_title(stage))
    });
    links.join("<span class=\"gar\">→</span>")
}

/// 同じ工程の資料の切り替え。要判断事項の一覧は設計資料ではないので、変更要求のほかでは並べない。
fn document_links(name: &BundleName, here: Here, is_change: bool) -> String {
    let link = |href: String, title: &str, about: &str, on: bool| {
        let (on, current) = if on { (" on", " aria-current=\"page\"") } else { ("", "") };
        format!("<a class=\"gk{on}\" href=\"{href}\"{current}><b>{title}</b><span>{about}</span></a>")
    };
    let mut links = if is_change {
        link(sheet_href(name), "変更の内容", "変える内容と決めること", matches!(here, Here::Sheet | Here::Checks))
    } else {
        let overview = link(overview_href(name), "概要", "決まっていること・図", matches!(here, Here::Overview));
        let detail = link(format!("/d/{}/", url_path(&name.to_string())), "全文", "細部まで全部", matches!(here, Here::Detail(_)));
        overview + &detail
    };
    links.push_str(&link(raw_href(name), "原文", "YAML のまま", matches!(here, Here::Raw)));
    format!("<div class=\"gkinds\" aria-label=\"この工程の資料\">{links}</div>")
}
