//! sdh explain の入口：最初のページ（ストーリー・設計資料・デモの 3 つ）と、ストーリーのページ・デモのページ。
//!
//! - `/`：3 つの入口。
//! - `/st/`：ストーリーの一覧。`/st/<STORY-…>`：ストーリーごとに、どう解決したか（機能・要求・受入基準と受領証の結果、変更要求、デモ、つながりの木）。
//! - `/spec/`：設計資料（今までの「仕様の全体像」の一覧。視野・戦略設計・戦術設計・機能仕様・実装と検証・変更要求）。
//! - `/demo/`：デモの一覧と再生。`/demo/<ファイル>` は、案件の `demo/` の中のファイル（sdh demo が作った HTML・音声・画像）をそのまま返す。
//! - 設計資料のページ（今までのページ）は、上に入口へ戻る帯を付け、「← 仕様の全体像」を設計資料の一覧へ向ける（decorate）。
//!
//! 入力（spec/・demo/・受領証）だけで決まる。判定はしない。

use std::path::Path;

use crate::show::html_escape as esc;
use crate::signoff;
use crate::spec::{self, Spec};
use crate::util::{glob, join};

/// 全ページの上に付ける帯の目印（二重に付けないため）。
const NAV_MARK: &str = "<!--sdh-top-nav-->";

/// 帯（トップ・ストーリー・設計資料・デモ）。
pub fn nav(current: &str) -> String {
    let item = |href: &str, label: &str, key: &str| {
        let (cur, extra) = if key == current { (" aria-current=\"page\"", "font-weight:700;border-bottom:2px solid currentColor;") } else { ("", "") };
        format!("<a href=\"{href}\"{cur} style=\"color:inherit;margin-right:18px;text-decoration:none;padding-bottom:2px;{extra}\">{label}</a>")
    };
    format!(
        "{NAV_MARK}<div class=\"sdh-top-nav\" style=\"font:14px/1.4 system-ui,sans-serif;padding:8px 16px;border-bottom:1px solid rgba(128,128,128,.3);display:flex;flex-wrap:wrap;align-items:center\"><b style=\"margin-right:20px\">sdh</b>{}{}{}{}</div>",
        item("/", "トップ", "top"),
        item("/st/", "ストーリー", "story"),
        item("/spec/", "設計資料", "spec"),
        item("/demo/", "デモ", "demo")
    )
}

/// 設計資料のページ（今までのページ）を、入口の中に置く：「仕様の全体像」へのリンクを設計資料の一覧（/spec/）へ向け、上に帯を付ける。
pub fn decorate(html: &str) -> String {
    if html.contains(NAV_MARK) {
        return html.to_string();
    }
    let h = html.replace("href=\"/\"", "href=\"/spec/\"").replace("href=\"/#", "href=\"/spec/#");
    insert_after_body(&h, &nav("spec"))
}

fn insert_after_body(html: &str, add: &str) -> String {
    let Some(i) = html.find("<body") else { return format!("{add}{html}") };
    let Some(j) = html[i..].find('>') else { return html.to_string() };
    let at = i + j + 1;
    format!("{}{add}{}", &html[..at], &html[at..])
}

/// 入口のページの飾り。色と字は設計資料の外枠（show::story_page_shell）のものを使う。
const CSS: &str = ":root{--s:#2f8f6f;--d:#b8643f;--h:#2f5d8a;--bad:#a33a2f}@media (prefers-color-scheme:dark){:root{--s:#7cc8ae;--d:#e9a37f;--h:#8fb8e6;--bad:#ec8a80}}\
.lead{color:var(--mut);margin:0 0 16px}.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:16px;margin:12px 0}\
a.card{display:block;background:var(--card);border:1px solid var(--line);border-radius:12px;padding:18px;color:inherit;text-decoration:none;border-top:6px solid var(--c,var(--s));transition:transform .15s,box-shadow .15s}\
a.card:hover{box-shadow:0 6px 20px rgba(0,0,0,.08);transform:translateY(-2px)}.card h2{margin:0 0 6px;border:0;padding:0}.card p{margin:0;color:var(--mut)}.card .n{font-size:32px;font-weight:700;color:var(--c,var(--s))}\
.box{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:12px 16px;margin:10px 0}.story{border-left:5px solid var(--s);font-size:17px}\
.ok{color:var(--ok);font-weight:600}.bad{color:var(--bad);font-weight:600}.mute{color:var(--mut)}pre{background:var(--card);border:1px solid var(--line);border-radius:8px;padding:12px;overflow:auto;font-size:13px;line-height:1.5}\
.dtree ul{margin:6px 0 4px;padding-left:22px;border-left:2px solid var(--line)}.dtree li{margin:8px 0;list-style:none}.dt-root{margin-bottom:4px}\
.dt-item{display:flex;flex-direction:column;gap:2px;width:100%;text-align:left;font:inherit;color:inherit;background:var(--card);border:1px solid var(--line);border-left:5px solid var(--line);border-radius:8px;padding:8px 12px;cursor:pointer}\
.dt-item:hover{border-left-color:var(--d)}.dt-item[aria-pressed=true]{border-color:var(--d);border-left-color:var(--d);box-shadow:0 2px 10px rgba(0,0,0,.08)}.dt-root>.dt-item{font-size:17px}\
.dt-t b{margin-right:8px}.dt-s{color:var(--mut);font-size:14px}.dt-m{color:var(--mut);font-size:12px}.dt-none{padding:8px 12px}\
.dt-chaps{margin:6px 0 0 12px;font-size:13px;color:var(--mut)}.dt-chap{display:inline-block;margin:2px 6px 2px 0;padding:1px 10px;border:1px solid var(--line);border-radius:12px;color:inherit;text-decoration:none}.dt-chap:hover{border-color:var(--d)}\
.dplay{margin-top:20px}.dplay h2{margin-bottom:2px}.dplay iframe{width:100%;height:min(80vh,760px);border:1px solid var(--line);border-radius:10px;background:#fff}\
.tag{display:inline-block;font-size:12px;border:1px solid var(--line);border-radius:10px;padding:0 8px;margin-right:6px;color:var(--mut)}\
details>summary{cursor:pointer}details table{margin-top:10px}\
@media (max-width:760px){.dplay iframe{height:60vh}}";

fn page(title: &str, current: &str, body: &str) -> String {
    insert_after_body(&crate::show::story_page_shell(title, CSS, body), &nav(current))
}

/// 「誰として、何をしたい。なぜなら、…」。
fn sentence(st: &spec::Story) -> String {
    format!("<b>{}</b>として、<b>{}</b>。<br>なぜなら、{}。", esc(&st.who), esc(&st.want), esc(st.so_that.trim_end_matches('。')))
}

fn story_title(st: &spec::Story) -> String {
    if st.title.is_empty() { st.want.clone() } else { st.title.clone() }
}

/// 受入基準の結果。今のコミットの受領証があればそれ、無ければいちばん新しい受領証から。
/// 返すのは、結果と、どの時点の結果かの説明（今のコミットのものなら空）。
fn receipt_results(root: &Path) -> (std::collections::BTreeMap<String, String>, String) {
    let git = |args: &[&str]| crate::gitx::run(root, args);
    if let Ok((r, _)) = crate::attest::find_receipt(root, &git) {
        return (r.results, String::new());
    }
    let latest = glob(root, &format!("{}/*.json", crate::attest::DIR))
        .into_iter()
        .filter_map(|f| crate::attest::load_receipt(root, crate::util::base(&f).trim_end_matches(".json")).ok())
        .max_by(|a, b| a.at.cmp(&b.at));
    match latest {
        Some(r) => {
            let c: String = r.commit.chars().take(10).collect();
            (r.results, format!("今のコミットの受領証が無いので、いちばん新しい受領証（コミット {c}・{}）の結果です", r.at.chars().take(16).collect::<String>()))
        }
        None => (Default::default(), "テストの受領証がまだありません".into()),
    }
}

/// 受入基準の結果の表示。
fn result_label(results: &std::collections::BTreeMap<String, String>, ac: &str) -> (&'static str, &'static str) {
    match results.get(ac).map(String::as_str) {
        Some("pass") => ("ok", "通過"),
        Some("fail") => ("bad", "失敗"),
        Some(x) if !x.is_empty() => ("mute", "未実行"),
        _ => ("mute", "結果なし"),
    }
}

/// デモの台本 1 つ（木に出す分）。
struct DemoEntry {
    /// demo/ からの HTML の場所（例：product.html）
    html: String,
    summary: String,
    /// 製品のデモの章（ストーリーと章の題）
    chapters: Vec<(String, String)>,
    title: String,
    kind: String,
    edition: String,
    change: String,
    story: String,
    built: bool,
    /// スライドの枚数（表紙・章の始めを含む）
    slides: usize,
    /// 通しで流したときの、およその長さ（秒）
    seconds: i64,
}

impl DemoEntry {
    fn is_product(&self) -> bool {
        self.kind == crate::cli::democmd::KIND_PRODUCT || self.kind == crate::cli::democmd::KIND_FULL
    }
    fn is_story(&self, id: &str) -> bool {
        self.kind == crate::cli::democmd::KIND_STORY && self.story == id
    }
    fn is_initial(&self) -> bool {
        self.edition == crate::cli::democmd::EDITION_INITIAL
    }
    fn label(&self) -> String {
        crate::cli::democmd::kind_label(&self.kind, &self.edition, &self.change)
    }
}

/// デモの木の 1 行。
enum TreeRow {
    /// 製品のデモ（index）
    Product(usize),
    /// ストーリー：最新のデモ（無ければ None）、初期版、変更点のデモ（index と、もとになったストーリーか）
    Story { id: String, latest: Option<usize>, initial: Option<usize>, changes: Vec<(usize, bool)> },
    /// どのストーリーにもつながらないデモ
    Loose(usize),
}

/// デモを木の順（製品 → ストーリーごとに最新・初期版・変更点）に並べ、木の行を返す。
/// 変更点のデモは、変更要求が影響するすべてのストーリーの下に並ぶ（並びの順では、最初に出る所に置く）。
fn ordered_demos(s: &Spec) -> (Vec<DemoEntry>, Vec<TreeRow>) {
    let mut pool: Vec<Option<DemoEntry>> = demos(&s.root).into_iter().map(Some).collect();
    let mut out: Vec<DemoEntry> = vec![];
    let mut rows = vec![];
    let take = |pool: &mut Vec<Option<DemoEntry>>, out: &mut Vec<DemoEntry>, f: &dyn Fn(&DemoEntry) -> bool| -> Vec<usize> {
        let mut got = vec![];
        for x in pool.iter_mut() {
            if x.as_ref().is_some_and(f) {
                out.push(x.take().unwrap());
                got.push(out.len() - 1);
            }
        }
        got
    };
    for i in take(&mut pool, &mut out, &|d| d.is_product()) {
        rows.push(TreeRow::Product(i));
    }
    // 変更要求 → 影響するストーリー
    let affected: Vec<(String, Vec<String>)> = s.changes.iter().map(|c| (c.value.id.clone(), crate::cli::democmd::change_stories(s, &c.value.id))).collect();
    let mut placed: std::collections::BTreeMap<String, usize> = Default::default();
    for st in &s.stories {
        let id = st.value.id.clone();
        let latest = take(&mut pool, &mut out, &|d| d.is_story(&id) && !d.is_initial()).first().copied();
        let initial = take(&mut pool, &mut out, &|d| d.is_story(&id) && d.is_initial()).first().copied();
        let mut changes = vec![];
        for (chg, sts) in &affected {
            if !sts.contains(&id) {
                continue;
            }
            let at = match placed.get(chg) {
                Some(i) => Some(*i),
                None => take(&mut pool, &mut out, &|d| d.kind == crate::cli::democmd::KIND_CHANGE && &d.change == chg).first().copied(),
            };
            if let Some(i) = at {
                placed.insert(chg.clone(), i);
                changes.push((i, sts.first() == Some(&id)));
            }
        }
        rows.push(TreeRow::Story { id, latest, initial, changes });
    }
    for i in take(&mut pool, &mut out, &|_| true) {
        rows.push(TreeRow::Loose(i));
    }
    (out, rows)
}

/// デモの選び先の名前（URL の # に使う。HTML の名前から .html を除いたもの）。
fn demo_key(d: &DemoEntry) -> String {
    d.html.trim_end_matches(".html").to_string()
}

/// デモの木（製品 → ストーリー → 最初の版・変更点）。項目を押すと、木の下でそのデモを再生する。
fn demo_tree(s: &Spec, ds: &[DemoEntry], rows: &[TreeRow]) -> String {
    let item = |i: usize, label: &str, extra: &str| {
        let d = &ds[i];
        let min = (d.seconds + 30) / 60;
        let len = if min >= 1 { format!("約 {min} 分") } else { format!("約 {} 秒", d.seconds) };
        let note = if d.built { String::new() } else { "<span class=\"bad\">HTML がまだありません（sdh demo で作る）</span>".to_string() };
        format!(
            "<button type=\"button\" class=\"dt-item\" data-key=\"{}\" data-src=\"/demo/{}\" aria-pressed=\"false\"><span class=\"dt-t\"><b>{}</b><span class=\"tag\">{}</span>{extra}</span><span class=\"dt-s\">{}</span><span class=\"dt-m\">スライド {} 枚・{len}</span>{note}</button>",
            esc(&demo_key(d)),
            esc(&d.html),
            esc(&d.title),
            esc(label),
            esc(&d.summary),
            d.slides
        )
    };
    let story_key = |id: &str| rows.iter().find_map(|r| match r {
        TreeRow::Story { id: x, latest: Some(i), .. } if x == id => Some(demo_key(&ds[*i])),
        _ => None,
    });
    let mut top = String::new();
    let mut stories = String::new();
    let mut loose = String::new();
    for r in rows {
        match r {
            TreeRow::Product(i) => {
                // 製品のデモの章：押すと、その章のストーリーのデモへ移る
                let chaps: String = ds[*i]
                    .chapters
                    .iter()
                    .enumerate()
                    .filter_map(|(n, (st, title))| story_key(st).map(|k| format!("<a class=\"dt-chap\" href=\"#{}\" data-go=\"{}\">第 {} 章　{}</a>", esc(&k), esc(&k), n + 1, esc(title))))
                    .collect();
                top += &format!("<div class=\"dt-root\">{}{}</div>", item(*i, &ds[*i].label(), ""), if chaps.is_empty() { String::new() } else { format!("<div class=\"dt-chaps\">章から、ストーリーのデモへ：{chaps}</div>") });
            }
            TreeRow::Story { id, latest, initial, changes } => {
                let name = s.stories.iter().find(|x| &x.value.id == id).map(|x| story_title(&x.value)).unwrap_or_default();
                let head = match latest {
                    Some(i) => item(*i, "ストーリーのデモ", ""),
                    None => format!("<div class=\"dt-none\"><b>{}</b>　<span class=\"mute\">ストーリーのデモはまだありません</span></div>", esc(&name)),
                };
                let mut kids = String::new();
                if let Some(i) = initial {
                    kids += &format!("<li>{}</li>", item(*i, "最初の版", ""));
                }
                for (i, origin) in changes {
                    kids += &format!("<li>{}</li>", item(*i, &ds[*i].label(), if *origin { "<span class=\"tag\">もとのストーリー</span>" } else { "" }));
                }
                stories += &format!("<li>{head}{}</li>", if kids.is_empty() { String::new() } else { format!("<ul>{kids}</ul>") });
            }
            TreeRow::Loose(i) => loose += &format!("<li>{}</li>", item(*i, &ds[*i].label(), "")),
        }
    }
    if top.is_empty() {
        top = "<div class=\"dt-root mute\">製品のデモはまだありません</div>".into();
    }
    let mut out = format!("<nav class=\"dtree\" aria-label=\"デモの木\">{top}<ul>{stories}</ul>");
    if !loose.is_empty() {
        out += &format!("<p class=\"mute\">ストーリーにつながらないデモ</p><ul>{loose}</ul>");
    }
    out + "</nav>"
}

fn demos(root: &Path) -> Vec<DemoEntry> {
    let mut out = vec![];
    for rel in glob(root, "demo/*.yaml") {
        let Ok(crate::cli::democmd::Loaded { demo: d, .. }) = crate::cli::democmd::load_demo(root, &rel) else { continue };
        let html = format!("{}.html", crate::util::base(&rel).trim_end_matches(".yaml"));
        let built = join(root, &format!("demo/{html}")).exists();
        let chapters = d.chapters.iter().map(|c| (c.story.clone(), c.title.clone())).collect();
        let (slides, seconds) = (d.pages().len(), d.seconds());
        out.push(DemoEntry { html, summary: d.summary, chapters, title: d.title, kind: d.kind, edition: d.edition, change: d.change, story: d.story, built, slides, seconds });
    }
    out
}

/// 最初のページ：ストーリー・設計資料・デモ。
pub fn top_page(s: &Spec) -> String {
    let name = crate::show::system_name(s).unwrap_or_default();
    let purpose = s.context_map.as_ref().map(|m| m.value.purpose.trim().to_string()).unwrap_or_default();
    let ds = demos(&s.root);
    let bundles = signoff::all_bundles(s);
    let body = format!(
        "<h1>{}</h1><p class=\"lead\">{}</p><div class=\"cards\">\
<a class=\"card\" href=\"/st/\" style=\"--c:var(--s)\"><div class=\"n\">{}</div><h2>ストーリー</h2><p>誰として・何をしたい・なぜなら。それぞれを、どの機能で、どう解決したか</p></a>\
<a class=\"card\" href=\"/spec/\" style=\"--c:var(--h)\"><div class=\"n\">{}</div><h2>設計資料</h2><p>視野・戦略設計・戦術設計・機能仕様・実装と検証・変更要求。判断票と解説の音声付き</p></a>\
<a class=\"card\" href=\"/demo/\" style=\"--c:var(--d)\"><div class=\"n\">{}</div><h2>デモ</h2><p>出来上がったものの説明。製品のデモ、ストーリーごとのデモ、変更要求ごとの変更点のデモ</p></a></div>",
        esc(if name.is_empty() { "sdh explain" } else { &name }),
        esc(&purpose),
        s.stories.len(),
        bundles.len(),
        ds.len()
    );
    page(if name.is_empty() { "sdh explain" } else { &name }, "top", &body)
}

/// ストーリーの一覧。
pub fn stories_page(s: &Spec) -> String {
    let (results, _) = receipt_results(&s.root);
    let mut body = String::from("<h1>ストーリー</h1><p class=\"lead\">人が相談した、誰として・何をしたい・なぜなら。選ぶと、どの機能で、どう解決したかを見られます。</p>");
    if s.stories.is_empty() {
        body += "<div class=\"box mute\">ストーリーはまだありません（作業の始めに、AI が聞いて spec/stories/ に残します）</div>";
    }
    if !s.stories.is_empty() {
        let ids: Vec<String> = s.stories.iter().map(|x| x.value.id.clone()).collect();
        body += "<h2>全体の図</h2>";
        body += &crate::show::story_figure(s, &ids, &results);
        body += "<h2>ストーリーの一覧</h2>";
    }
    body += "<div class=\"cards\">";
    for st in &s.stories {
        let v = &st.value;
        let feats: Vec<&spec::Feature> = s.features.iter().map(|f| &f.value).filter(|f| f.stories.contains(&v.id)).collect();
        let acs: Vec<&String> = feats.iter().flat_map(|f| f.acceptance.iter().map(|a| &a.id)).collect();
        let pass = acs.iter().filter(|a| results.get(**a).map(String::as_str) == Some("pass")).count();
        let changes = s.changes.iter().filter(|c| c.value.story == v.id).count();
        body += &format!(
            "<a class=\"card\" href=\"/st/{}\"><h2>{}</h2><p>{}</p><p style=\"margin-top:10px\"><span class=\"tag\">{}</span><span class=\"tag\">機能 {}</span><span class=\"tag\">受入基準 {}/{} 通過</span>{}</p></a>",
            crate::show::url_path(&v.id),
            esc(&story_title(v)),
            sentence(v),
            esc(&v.id),
            feats.len(),
            pass,
            acs.len(),
            if changes > 0 { format!("<span class=\"tag\">変更要求 {changes}</span>") } else { String::new() }
        );
    }
    body += "</div>";
    let loose: Vec<String> = s.features.iter().filter(|f| f.value.stories.is_empty()).map(|f| format!("{} {}", f.value.id, f.value.title)).collect();
    if !loose.is_empty() {
        body += &format!("<h2>ストーリーにつながっていない機能</h2><div class=\"box\">{}</div>", loose.iter().map(|l| esc(l)).collect::<Vec<_>>().join("<br>"));
    }
    page("ストーリー", "story", &body)
}

fn state_label(s: &Spec, bundle: &str, version: &str) -> String {
    let ev = signoff::evaluate(s, bundle, version);
    let (cls, label) = match ev.status.as_str() {
        signoff::VALID => ("ok", "有効"),
        signoff::STALE => ("bad", "失効"),
        _ => ("mute", "まだ"),
    };
    let by = ev.record.as_ref().filter(|_| ev.status == signoff::VALID).map(|r| if r.by == signoff::PANEL_BY { "（AI の合議）".to_string() } else { String::new() }).unwrap_or_default();
    format!("<span class=\"{cls}\">{}：{label}{by}</span>", signoff::kind_text(&ev.kind))
}

/// ストーリー 1 つ：どう解決したか。
pub fn story_page(s: &Spec, version: &str, id: &str) -> (u16, String) {
    let Some(st) = s.stories.iter().find(|x| x.value.id == id) else {
        return (404, page("ストーリー", "story", &format!("<p>ストーリー {} はありません。<a href=\"/st/\">一覧へ</a></p>", esc(id))));
    };
    let v = &st.value;
    let (results, when) = receipt_results(&s.root);
    let mut body = format!("<p><a href=\"/st/\">← ストーリーの一覧</a></p><h1>{}</h1><p class=\"lead\">{}</p><div class=\"box story\">{}</div>", esc(&story_title(v)), esc(&v.id), sentence(v));
    body += "<h2>図で見る</h2>";
    body += &crate::show::story_figure(s, std::slice::from_ref(&v.id), &results);
    if !v.questions.is_empty() {
        body += "<h2>進める中で人に聞いたこと</h2><table><tr><th>工程</th><th>問い</th><th>答え</th></tr>";
        for q in &v.questions {
            body += &format!("<tr><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&q.stage), esc(&q.q), esc(&q.a));
        }
        body += "</table>";
    }
    // どう解決したか：機能ごとに、目的・要求・受入基準（受領証の結果）・触れる業務の区切り
    let feats: Vec<&spec::Feature> = s.features.iter().map(|f| &f.value).filter(|f| f.stories.contains(&v.id)).collect();
    let changes: Vec<&spec::Change> = s.changes.iter().map(|c| &c.value).filter(|c| c.story == v.id).collect();
    body += "<h2>どう解決したか（詳しく）</h2>";
    if feats.is_empty() && changes.is_empty() {
        body += "<div class=\"box mute\">まだ機能仕様・変更要求につながっていません</div>";
    }
    if !feats.is_empty() {
        let acs: Vec<&spec::Acceptance> = feats.iter().flat_map(|f| f.acceptance.iter()).collect();
        let pass = acs.iter().filter(|a| results.get(&a.id).map(String::as_str) == Some("pass")).count();
        body += &format!(
            "<div class=\"box\">機能 {} 件・受入基準 {} 件のうち、テストの受領証で通っているもの {} 件。機能仕様 {}・実装と検証 {}{}</div>",
            feats.len(),
            acs.len(),
            pass,
            state_label(s, "feature", version),
            state_label(s, "verify", version),
            if when.is_empty() { String::new() } else { format!("<br><span class=\"mute\">{}</span>", esc(&when)) }
        );
    }
    for f in &feats {
        let n = f.acceptance.len();
        let ok = f.acceptance.iter().filter(|a| results.get(&a.id).map(String::as_str) == Some("pass")).count();
        let cls = if n > 0 && ok == n { "ok" } else if f.acceptance.iter().any(|a| results.get(&a.id).map(String::as_str) == Some("fail")) { "bad" } else { "mute" };
        body += &format!(
            "<details class=\"box\"><summary><b>{} {}</b>　<span class=\"{cls}\">受入基準 {ok} / {n} 通過</span>{}</summary>",
            esc(&f.id),
            esc(&f.title),
            if f.purpose.is_empty() { String::new() } else { format!("<br><span class=\"mute\">何のために：{}</span>", esc(&f.purpose)) }
        );
        body += "<table><tr><th>要求</th><th>受入基準と結果</th><th>業務の区切り</th></tr>";
        for r in &f.requirements {
            let acs: Vec<String> = f
                .acceptance
                .iter()
                .filter(|a| a.requirement == r.id)
                .map(|a| {
                    let (cls, label) = result_label(&results, &a.id);
                    format!("{} <span class=\"{cls}\">{label}</span>", esc(&a.id))
                })
                .collect();
            let ctx = r.touches.as_ref().map(|t| t.context.clone()).unwrap_or_default();
            let ctx = s.context_map.as_ref().and_then(|m| m.value.contexts.iter().find(|c| c.name == ctx).map(|c| if c.title.is_empty() { c.name.clone() } else { format!("{}（{}）", c.title, c.name) })).unwrap_or(ctx);
            let ears: String = r.ears.chars().take(120).collect::<String>() + if r.ears.chars().count() > 120 { "…" } else { "" };
            body += &format!("<tr><td><b>{}</b><br>{}</td><td>{}</td><td>{}</td></tr>", esc(&r.id), esc(&ears), acs.join("<br>"), esc(&ctx));
        }
        body += "</table></details>";
    }
    for c in &changes {
        body += &format!(
            "<h3>変更要求 {} {}</h3><div class=\"box\">{}<br><span class=\"mute\">変える要素：{}</span><br>{}</div>",
            esc(&c.id),
            esc(&c.title),
            esc(&c.rationale),
            esc(&c.affects.join("・")),
            state_label(s, &format!("change:{}", c.id), version)
        );
    }
    // デモ：このストーリーのデモ（最新・初期版）と、このストーリーに影響する変更要求の変更点のデモ（デモの木と同じ）
    let (all, rows) = ordered_demos(s);
    let mut listed: Vec<usize> = vec![];
    for r in &rows {
        if let TreeRow::Story { id, latest, initial, changes } = r
            && id == &v.id
        {
            listed.extend(latest.iter().chain(initial.iter()).copied());
            listed.extend(changes.iter().map(|(i, _)| *i));
        }
    }
    if !listed.is_empty() {
        body += "<h2>デモ</h2><div class=\"box\">";
        for i in listed {
            let d = &all[i];
            let label = if d.is_story(&v.id) && !d.is_initial() { "ストーリーのデモ".to_string() } else if d.is_initial() { "最初の版".to_string() } else { d.label() };
            body += &format!("<a href=\"/demo/#{}\">{}</a>（{}）<br>", esc(&demo_key(d)), esc(&d.title), esc(&label));
        }
        body += "</div>";
    }
    if let Some(t) = crate::cli::storycmd::tree_text(s, &v.id, 2) {
        let t = t.replace("。--depth を増やすと出る", "");
        body += &format!("<h2>つながり</h2><p class=\"mute\">ストーリーから機能・要求へのつながり（受入基準と業務の区切りは、上の表）</p><pre>{}</pre>", esc(&t));
    }
    (200, page(&story_title(v), "story", &body))
}

/// デモ：上にデモの木、下に選んだデモ 1 本のスライド（sdh demo が作った HTML。読み上げ付き）。
/// 木の項目を押すと、下のスライドが替わる。選んだデモは URL の # に入れる（共有すると同じデモが開く）。
/// スライドの中の「このストーリーのデモを詳しく見る」は、木の選択もそのストーリーへ移す（postMessage）。
pub fn demo_page(s: &Spec) -> String {
    let (ds, rows) = ordered_demos(s);
    let mut body = String::from("<h1>デモ</h1><p class=\"lead\">出来上がったものを、スライドと読み上げで紹介します。まず製品のデモで全体を見て、気になったストーリーを木から選ぶと、詳しいデモが下で再生されます。</p>");
    if ds.is_empty() {
        body += "<div class=\"box mute\">デモはまだありません（検証まで済むと、AI が demo/ に作ります）</div>";
        return page("デモ", "demo", &body);
    }
    body += &demo_tree(s, &ds, &rows);
    body += &format!(
        "<section class=\"dplay\" aria-live=\"polite\"><h2 id=\"dp-title\"></h2><p id=\"dp-sum\" class=\"mute\"></p><iframe id=\"player\" title=\"デモ\" allow=\"autoplay\" data-src0=\"/demo/{}\"></iframe><p class=\"mute\">▶ で再生、← → で前後のスライド、Space で一時停止。読み上げは VOICEVOX:四国めたん。</p></section>",
        esc(&ds[0].html)
    );
    body += r#"<script>(function(){var f=document.getElementById('player'),bs=[].slice.call(document.querySelectorAll('.dt-item')),t=document.getElementById('dp-title'),sm=document.getElementById('dp-sum');
function pick(key,scroll){var b=bs.filter(function(x){return x.dataset.key===key})[0]||bs[0];if(!b)return;bs.forEach(function(x){x.setAttribute('aria-pressed',x===b)});
if(f.getAttribute('src')!==b.dataset.src)f.setAttribute('src',b.dataset.src);t.textContent=b.querySelector('b').textContent;sm.textContent=b.querySelector('.dt-s').textContent;
if(location.hash.slice(1)!==b.dataset.key)history.replaceState(null,'','#'+b.dataset.key);if(scroll)f.scrollIntoView({behavior:'smooth',block:'start'})}
bs.forEach(function(b){b.onclick=function(){pick(b.dataset.key,true)}});
[].forEach.call(document.querySelectorAll('[data-go]'),function(a){a.onclick=function(e){e.preventDefault();pick(a.dataset.go,true)}});
window.addEventListener('message',function(e){var d=e.data;if(d&&d.sdhDemo){pick(String(d.sdhDemo).replace(/\.html$/,''),false)}});
window.addEventListener('hashchange',function(){pick(location.hash.slice(1),false)});
pick(decodeURIComponent(location.hash.slice(1)),false);})();</script>"#;
    page("デモ", "demo", &body)
}

/// 案件の demo/ の中のファイル（sdh demo が作った HTML・音声・画像）。demo/ の外は返さない。
pub fn demo_file(root: &Path, rel: &str) -> Option<(&'static str, Vec<u8>)> {
    if rel.is_empty() || rel.contains("..") || rel.starts_with('/') || rel.contains('\\') {
        return None;
    }
    let ctype = match rel.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    std::fs::read(join(root, &format!("demo/{rel}"))).ok().map(|b| (ctype, b))
}

/// 書き出し（zip）に入れる demo/ のファイル（demo/ からの相対の場所）。
pub fn demo_files(root: &Path) -> Vec<String> {
    let mut out = vec![];
    for pat in ["demo/*.html", "demo/audio/*/*.mp3", "demo/audio/*/*.wav", "demo/assets/*", "demo/assets/*/*"] {
        for f in glob(root, pat) {
            let rel = f.trim_start_matches("demo/").to_string();
            if demo_file(root, &rel).is_some() {
                out.push(rel);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // 今までのページは、「仕様の全体像」へのリンクを設計資料の一覧へ向け、上に帯を付ける。二重には付けない。
    #[test]
    fn decorate_points_back_to_spec() {
        let h = decorate("<html><body class=\"x\"><a href=\"/\">← 仕様の全体像</a><a href=\"/#k\">x</a></body></html>");
        assert!(h.contains("<body class=\"x\">") && h.contains("href=\"/spec/\">← 仕様の全体像") && h.contains("href=\"/spec/#k\""), "{h}");
        assert!(h.contains("href=\"/st/\"") && h.contains("href=\"/demo/\"") && h.contains("href=\"/\""), "帯にはトップへのリンクがある：{h}");
        assert_eq!(decorate(&h), h);
    }

    // 入口・ストーリー・デモのページ：ストーリーの文、つながる機能、受入基準、デモの一覧が出る。
    #[test]
    fn story_and_demo_pages() {
        let td = crate::check::TempDir::new("sdh-portal-").unwrap();
        let root = td.path();
        let w = |p: &str, c: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c).unwrap();
        };
        w("spec/harness.yaml", "format: sdh/harness@1\n");
        w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
        w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\nname: 貸出\ncontexts:\n  - { name: a, title: 貸出 }\n");
        w("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\ntitle: 期限切れ\nas: 司書\nwant: 期限切れを見たい\nso_that: 督促のため\nquestions:\n  - { stage: feature, q: 休館日は, a: 入れない }\n");
        w("spec/features/FEAT-0001.yaml", "format: sdh/feature@1\nid: FEAT-0001\ntitle: 一覧\nstories: [STORY-0001]\nrequirements:\n  - { id: REQ-0001-01, ears: 出す, rationale: r, touches: { context: a } }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }\n");
        w("demo/product.yaml", "format: sdh/demo@1\nkind: product\ntitle: お披露目\nchapters:\n  - { story: STORY-0001, title: 督促を漏らさない, narration: 帳票をめくって探していた }\nscenes:\n  - { title: a, story: STORY-0001, narration: b }\n");
        w("demo/story-STORY-0001.yaml", "format: sdh/demo@1\nkind: story\nstory: STORY-0001\ntitle: 期限切れの一覧\nscenes:\n  - { title: a, narration: b }\n");
        w("demo/story-STORY-0001-initial.yaml", "format: sdh/demo@1\nkind: story\nedition: initial\nstory: STORY-0001\ntitle: 最初の一覧\nscenes:\n  - { title: a, narration: b }\n");
        let s = crate::spec::load(root).unwrap().0;
        let top = top_page(&s);
        assert!(top.contains("href=\"/st/\"") && top.contains("href=\"/spec/\"") && top.contains("href=\"/demo/\""), "{top}");
        let list = stories_page(&s);
        assert!(list.contains("href=\"/st/STORY-0001\"") && list.contains("期限切れを見たい") && list.contains("機能 1"), "{list}");
        let (code, one) = story_page(&s, "0.6.0", "STORY-0001");
        assert_eq!(code, 200);
        for want in ["<b>司書</b>として", "休館日は", "FEAT-0001 一覧", "AC-0001-01", "貸出（a）", "/demo/#story-STORY-0001\">期限切れの一覧", "/demo/#story-STORY-0001-initial\">最初の一覧", "つながり"] {
            assert!(one.contains(want), "{want} がありません：{one}");
        }
        assert_eq!(story_page(&s, "0.6.0", "STORY-9999").0, 404);
        let demo = demo_page(&s);
        assert!(demo.contains("data-src=\"/demo/product.html\"") && demo.contains("HTML がまだありません"), "{demo}");
        // 木：製品 → ストーリー → 最初の版。木の下に、選んだデモ 1 本を流す枠が 1 つだけある（スライドごとの一覧は出さない）
        let tree = &demo[demo.find("class=\"dtree\"").unwrap()..];
        let (p, l, i) = (tree.find("data-key=\"product\"").unwrap(), tree.find("data-key=\"story-STORY-0001\"").unwrap(), tree.find("data-key=\"story-STORY-0001-initial\"").unwrap());
        assert!(p < l && l < i, "{tree}");
        assert!(demo.find("class=\"dtree\"").unwrap() < demo.find("id=\"player\"").unwrap(), "木が上、再生が下");
        assert_eq!(demo.matches("<iframe").count(), 1, "{demo}");
        assert!(!demo.contains("場面"), "スライドを「場面」と呼ばない：{demo}");
        // 製品のデモの章から、ストーリーのデモを選べる。枚数と長さも出る
        assert!(demo.contains("第 1 章　督促を漏らさない") && demo.contains("data-go=\"story-STORY-0001\"") && demo.contains("スライド 3 枚"), "{demo}");
    }

    #[test]
    fn demo_file_stays_inside_demo() {
        let root = Path::new(".");
        assert!(demo_file(root, "../Cargo.toml").is_none());
        assert!(demo_file(root, "/etc/passwd").is_none());
        assert!(demo_file(root, "full.yaml").is_none(), "台本の YAML は返さない");
    }
}
