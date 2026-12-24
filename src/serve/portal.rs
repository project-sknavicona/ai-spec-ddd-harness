//! sdh explain の入口：最初のページ（ストーリー・設計資料・デモの 3 つ）と、ストーリーのページ・デモのページ。
//!
//! - `/`：3 つの入口。
//! - `/st/`：ストーリーの一覧。`/st/<STORY-…>`：ストーリーごとに、どう解決したか（機能・要求・受入基準と受領証の結果、変更要求、デモ、つながりの木）。
//! - `/spec/`：設計資料（今までの「仕様の全体像」の一覧。検査範囲・戦略設計・戦術設計・機能仕様・実装と検証・変更要求）。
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
        "{NAV_MARK}<div class=\"sdh-top-nav\" style=\"font:14px/1.4 system-ui,sans-serif;padding:8px 16px;border-bottom:1px solid rgba(128,128,128,.3)\"><div style=\"max-width:960px;margin:0 auto;display:flex;flex-wrap:wrap;align-items:center\">{}{}{}{}</div></div>",
        item("/", "トップ", "top"),
        item("/demo/", "① デモ", "demo"),
        item("/st/", "② 要望", "story"),
        item("/spec/", "③ 設計資料", "spec")
    )
}

/// 設計資料のページ（今までのページ）を、入口の中に置く：「仕様の全体像」へのリンクを設計資料の一覧（/spec/）へ向け、上に帯を付ける。
pub fn decorate(html: &str) -> String {
    if html.contains(NAV_MARK) {
        return html.to_string();
    }
    let h = html.replace("href=\"/\"", "href=\"/spec/\"").replace("href=\"/#", "href=\"/spec/#");
    let h = insert_after_body(&h, &nav("spec"));
    // 見出しと図ごとの「？ 見方」（順番に説明する案内）
    match h.rfind("</body>") {
        Some(i) => format!("{}{}{}", &h[..i], crate::show::guide_html(), &h[i..]),
        None => h,
    }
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
.dtree{margin-top:8px}.dt-h{font-size:18px;margin:20px 0 8px}.dt-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(280px,1fr));gap:12px}.dt-one{grid-template-columns:1fr}.dt-card{display:flex;flex-direction:column;gap:6px}\
.dt-item{display:flex;flex-direction:column;gap:4px;width:100%;height:100%;text-align:left;font:inherit;color:inherit;background:var(--card);border:1px solid var(--line);border-top:5px solid var(--d);border-radius:10px;padding:12px 14px;cursor:pointer}\
.dt-item:hover{box-shadow:0 4px 14px rgba(0,0,0,.08)}.dt-item[aria-pressed=true]{border-color:var(--d);box-shadow:0 0 0 2px var(--d)}.dt-t{font-weight:700;font-size:16px}.dt-s{color:var(--mut);font-size:14px}.dt-m{color:var(--d);font-size:13px;font-weight:600;margin-top:auto}\
.dt-grid:not(.dt-one) .dt-card{display:grid;grid-row:span 2;grid-template-rows:subgrid;row-gap:6px}.dt-more{display:flex;flex-wrap:wrap;gap:6px;align-content:flex-start}.dt-chg{width:100%;display:flex;flex-direction:column;gap:6px;border-left:3px solid var(--d);padding-left:10px;margin-top:6px}.dt-chg p{margin:0;font-size:13px;color:var(--mut)}.dt-chg .dt-small{width:100%}.dt-d{display:block;color:var(--mut);font-size:12px;font-weight:400}.dt-past-a{display:block;padding:6px 0;border-bottom:1px solid var(--line)}.dt-past{display:flow-root}.dt-past>summary{cursor:pointer;color:var(--d);font-size:13px;font-weight:600;padding:4px 0}.dt-past[open]>summary{display:none}.dt-past>.dt-small{margin-bottom:6px}.dt-chg .dt-small .dt-t::before{content:'▶ ';color:var(--d)}.dt-small{display:inline-block;width:auto;height:auto;border-top-width:1px;padding:4px 10px;font-size:13px}.dt-small .dt-t{font-size:13px;font-weight:600}.dt-none{padding:12px 14px;border:1px dashed var(--line);border-radius:10px}\
.dplay{margin-top:20px}.dplay h2{margin-bottom:2px}.dplay iframe{width:100%;height:min(80vh,760px);border:1px solid var(--line);border-radius:10px;background:#fff}\
.ask{display:grid;grid-template-columns:6em minmax(0,1fr);gap:2px 10px;margin:4px 0}.askh{color:var(--mut);font-size:13px;font-weight:700;padding-top:2px}.done li{margin:8px 0}.read{max-width:960px;margin:0 auto}.cards.one{grid-template-columns:1fr}.dev{margin-top:28px}.dev>summary{font-weight:700}.go{display:inline-block;margin:10px 0 4px;padding:9px 16px;border-radius:8px;background:var(--acc);color:#fff!important;text-decoration:none;font-weight:700}\
.tag{display:inline-block;font-size:12px;border:1px solid var(--line);border-radius:10px;padding:0 8px;margin-right:6px;color:var(--mut)}\
details>summary{cursor:pointer}details table{margin-top:10px}\
@media (max-width:760px){.dplay iframe{height:60vh}}";

fn page(title: &str, current: &str, body: &str) -> String {
    insert_after_body(&crate::show::story_page_shell(title, CSS, body), &nav(current))
}

/// 要望の中身：使う人・したいこと・理由（仕様の as・want・so_that を、見出しを付けて並べる）。
fn sentence(st: &spec::Story) -> String {
    let end = |t: &str| format!("{}。", esc(t.trim().trim_end_matches('。')));
    format!(
        "<span class=\"ask\"><span class=\"askh\">使う人</span><span>{}</span></span><span class=\"ask\"><span class=\"askh\">したいこと</span><span>{}</span></span><span class=\"ask\"><span class=\"askh\">理由</span><span>{}</span></span>",
        esc(&st.who),
        end(&st.want),
        end(&st.so_that)
    )
}

/// 受入基準の結果を数えて、文にする。
fn tested<'a>(results: &std::collections::BTreeMap<String, String>, acs: impl Iterator<Item = &'a String>) -> String {
    let (mut pass, mut fail, mut all) = (0, 0, 0);
    for a in acs {
        all += 1;
        match results.get(a).map(String::as_str) {
            Some("pass") => pass += 1,
            Some("fail") => fail += 1,
            _ => {}
        }
    }
    crate::show::tested_text(pass, fail, all)
}

fn story_title(st: &spec::Story) -> String {
    if st.title.is_empty() { st.want.clone() } else { st.title.clone() }
}

/// コミットしていない変更がある状態で作った受領証の断り書き（要判断事項の V2 と同じこと）。
const DIRTY_RESULTS: &str = "保存（コミット）していない変更がある状態で確認した結果なので、今の内容の結果とは限りません";

/// 受入基準の結果。今のコミットの受領証があればそれ、無ければいちばん新しい受領証から。
/// 返すのは、結果と、どの時点の結果かの説明（今のコミットのものなら空）。
fn receipt_results(root: &Path) -> (std::collections::BTreeMap<String, String>, String) {
    let git = |args: &[&str]| crate::gitx::run(root, args);
    if let Ok((r, _)) = crate::attest::find_receipt(root, &git) {
        let when = if r.dirty { DIRTY_RESULTS.to_string() } else { String::new() };
        return (r.results, when);
    }
    let latest = crate::attest::latest_receipt(root);
    match latest {
        Some(r) => {
            let c: String = r.commit.chars().take(10).collect();
            (r.results, format!("今のコミットの受領証が無いので、いちばん新しい受領証（コミット {c}・{}）の結果です", r.at.chars().take(16).collect::<String>()))
        }
        None => (Default::default(), "テストの受領証がまだありません".into()),
    }
}

/// 古い受領証の結果を出すときの断り書き（初めて読む人のところ用。sdh の用語を出さない）。今のコミットの結果か、結果が無ければ空。
fn old_results_note(root: &Path, when: &str) -> String {
    if when.is_empty() {
        return String::new();
    }
    if when == DIRTY_RESULTS {
        return format!("<p class=\"mute\">テストの結果は、{DIRTY_RESULTS}。</p>");
    }
    let Some(r) = crate::attest::latest_receipt(root) else { return String::new() };
    let c: String = r.commit.chars().take(10).collect();
    format!("<p class=\"mute\">テストの結果は、{}に確認したとき（コミット {}）のものです。その後に変えた内容では、まだ確認していません。</p>", esc(&crate::serve::export::jp_date(&r.at)), esc(&c))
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
#[derive(Default)]
struct DemoEntry {
    /// demo/ からの HTML の場所（例：product.html）
    html: String,
    summary: String,
    title: String,
    kind: String,
    edition: String,
    change: String,
    story: String,
    built: bool,
    /// 製品の紹介文（製品のデモの about）
    about: String,
    /// スライドの枚数（表紙・章の始めを含む）
    slides: usize,
    /// 通しで流したときの、およその長さ（秒）
    seconds: i64,
    /// 変えた日・最初に作った日（YYYY-MM-DD。分からなければ空）
    date: String,
    /// 読み上げの声のクレジット
    credit: String,
    /// 台本を読めない
    broken: bool,
}

impl DemoEntry {
    /// 通しで流したときの、およその長さ（最初のページとデモのページで同じ書き方にする）。
    fn length(&self) -> String {
        let min = (self.seconds + 30) / 60;
        if min >= 1 { format!("約 {min} 分") } else { format!("約 {} 秒", self.seconds) }
    }

    fn is_product(&self) -> bool {
        self.kind == crate::cli::democmd::KIND_PRODUCT || self.kind == crate::cli::democmd::KIND_FULL
    }
    fn is_story(&self, id: &str) -> bool {
        self.kind == crate::cli::democmd::KIND_STORY && self.story == id
    }
    fn is_initial(&self) -> bool {
        self.edition == crate::cli::democmd::EDITION_INITIAL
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
/// 要望の「これまでの変更」：変更点のデモと最初の版を、新しい順に並べたもの（index）。
/// 日付の分からない変更は、まだコミットしていないものなので先頭。最初の版は、いつも最後。
fn history(ds: &[DemoEntry], initial: Option<usize>, changes: &[(usize, bool)]) -> Vec<usize> {
    let mut v: Vec<usize> = changes.iter().map(|(i, _)| *i).collect();
    v.sort_by(|a, b| {
        let k = |i: &usize| (ds[*i].date.is_empty(), ds[*i].date.clone(), ds[*i].change.clone());
        k(b).cmp(&k(a))
    });
    v.extend(initial);
    v
}

/// 変更の一覧に出す名前（最初の版は、題によらず同じ言い方にする）。
fn history_title(d: &DemoEntry) -> &str {
    if d.is_initial() { "最初に作ったときの版" } else { &d.title }
}

/// 日付の表示（分からなければ空）。
fn date_html(d: &DemoEntry) -> String {
    if d.date.is_empty() { String::new() } else { format!("<span class=\"dt-d\">{}</span>", esc(&crate::serve::export::jp_date(&d.date))) }
}

/// 初めから見せる変更の数と、「さらに過去の変更を見る」で 1 回に増やす数。
const HISTORY_FIRST: usize = 3;
const HISTORY_STEP: usize = 5;

/// 長くなる一覧を畳む。初めは HISTORY_FIRST 件だけ見せ、押すたびに HISTORY_STEP 件ずつ過去へさかのぼる（スクリプトは要らない）。
fn fold_history(items: &[String]) -> String {
    let (now, past) = items.split_at(items.len().min(HISTORY_FIRST));
    let mut out = now.concat();
    let steps: Vec<&[String]> = past.chunks(HISTORY_STEP).collect();
    let mut rest = past.len();
    for c in &steps {
        out += &format!("<details class=\"dt-past\"><summary>さらに過去の変更を見る（あと {rest} 件）</summary>{}", c.concat());
        rest -= c.len();
    }
    out + &"</details>".repeat(steps.len())
}

fn demo_key(d: &DemoEntry) -> String {
    d.html.trim_end_matches(".html").to_string()
}

/// デモの一覧：「全体の紹介」（製品のデモ）と「要望ごとの紹介」（ストーリーのデモ）を、同じ幅のカードで並べる。
/// 押すと、一覧の下で、そのデモを最初から再生する。最初の版と変更点のデモは、要望のカードの中の小さなボタンにする。
/// 見出しには、台本の題ではなく、ストーリーの名前（平易な言葉）を使う。sdh の用語（製品のデモ・ストーリー・木・章）は出さない。
fn demo_tree(s: &Spec, ds: &[DemoEntry], rows: &[TreeRow]) -> String {
    // まだ作っていないデモは、押せないボタンにする（開くファイルが無いため）
    let src = |d: &DemoEntry| if d.built { format!(" data-src=\"/demo/{}\"", esc(&d.html)) } else { " disabled".to_string() };
    let play = |d: &DemoEntry| match (&d.broken, d.built) {
        (true, _) => "<span class=\"bad\">台本に誤りがあり、再生できません</span>".to_string(),
        (_, false) => "<span class=\"bad\">まだ作られていません</span>".to_string(),
        _ => format!("<span class=\"dt-m\">▶ 再生する（スライド {} 枚・{}）</span>", d.slides, d.length()),
    };
    let sentences = |t: &str| -> String { t.split_inclusive('。').map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| format!("<span style=\"display:block\">{}</span>", esc(x))).collect() };
    let card = |i: usize, title: &str, text: &str, extra: &str| {
        let d = &ds[i];
        format!(
            "<div class=\"dt-card\"><button type=\"button\" class=\"dt-item\" data-key=\"{}\"{} aria-pressed=\"false\"><span class=\"dt-t\">{}</span><span class=\"dt-s\">{}</span>{}</button>{extra}</div>",
            esc(&demo_key(d)),
            src(d),
            esc(title),
            text.split_inclusive('。').map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("<br>"),
            play(d)
        )
    };
    let small = |i: usize, label: &str| format!("<button type=\"button\" class=\"dt-item dt-small\" data-key=\"{}\"{} aria-pressed=\"false\">{}<span class=\"dt-t\">{}</span><span class=\"dt-s\" hidden>{}</span></button>", esc(&demo_key(&ds[i])), src(&ds[i]), date_html(&ds[i]), esc(label), esc(&ds[i].summary));
    let name = crate::show::system_name(s).unwrap_or_default();
    let mut top = String::new();
    let mut stories = String::new();
    let mut loose = String::new();
    for r in rows {
        match r {
            TreeRow::Product(i) => {
                let d = &ds[*i];
                let text = if d.about.trim().is_empty() { d.summary.clone() } else { d.about.clone() };
                let title = if name.is_empty() { "全体の紹介".to_string() } else { format!("{name} の全体の紹介") };
                top += &card(*i, &title, &sentences(&text), "");
            }
            TreeRow::Story { id, latest, initial, changes } => {
                let st = s.stories.iter().find(|x| &x.value.id == id).map(|x| story_title(&x.value)).unwrap_or_else(|| id.clone());
                let mut extra = String::new();
                let past: Vec<String> = history(ds, *initial, changes).into_iter().map(|i| small(i, history_title(&ds[i]))).collect();
                if !past.is_empty() {
                    extra += &format!("<div class=\"dt-chg\"><p>これまでの変更（新しい順）</p>{}</div>", fold_history(&past));
                }
                let extra = if extra.is_empty() { String::new() } else { format!("<div class=\"dt-more\">{extra}</div>") };
                match latest {
                    Some(i) => stories += &card(*i, &st, &sentences(&ds[*i].summary), &extra),
                    None => stories += &format!("<div class=\"dt-card\"><div class=\"dt-none\"><span class=\"dt-t\">{}</span><span class=\"dt-s mute\">紹介のスライドは、まだありません。</span></div>{extra}</div>", esc(&st)),
                }
            }
            TreeRow::Loose(i) => loose += &card(*i, &ds[*i].title, &sentences(&ds[*i].summary), ""),
        }
    }
    let mut out = String::from("<div class=\"dtree\">");
    if !top.is_empty() {
        out += &format!("<h2 class=\"dt-h\">全体の紹介</h2><div class=\"dt-grid dt-one\">{top}</div>");
    }
    if !stories.is_empty() {
        out += &format!("<h2 class=\"dt-h\">要望ごとの紹介</h2><p class=\"mute\" style=\"margin-top:0\">使う人の要望ごとに分けた紹介です。見たいところだけを見るときに選んでください。</p><div class=\"dt-grid\">{stories}</div>");
    }
    if !loose.is_empty() {
        out += &format!("<h2 class=\"dt-h\">そのほかの紹介</h2><div class=\"dt-grid\">{loose}</div>");
    }
    out + "</div>"
}

fn demos(root: &Path) -> Vec<DemoEntry> {
    let mut out = vec![];
    for rel in glob(root, "demo/*.yaml") {
        let html = format!("{}.html", crate::util::base(&rel).trim_end_matches(".yaml"));
        let Ok(crate::cli::democmd::Loaded { demo: d, .. }) = crate::cli::democmd::load_demo(root, &rel) else {
            // 読めない台本も、黙って消さずに一覧に出す。種類とストーリーは、決まった名前（product・story-<STORY>・change-<CHG>）から分かる
            let stem = html.trim_end_matches(".html").to_string();
            let (kind, story) = if stem == "product" {
                (crate::cli::democmd::KIND_PRODUCT, String::new())
            } else if let Some(x) = stem.strip_prefix("story-").filter(|x| !x.ends_with("-initial")) {
                (crate::cli::democmd::KIND_STORY, x.to_string())
            } else {
                ("", String::new())
            };
            out.push(DemoEntry { title: stem, html, kind: kind.to_string(), story, broken: true, ..Default::default() });
            continue;
        };
        let built = join(root, &format!("demo/{html}")).exists();
        let credit = d.voice().credit;
        let (slides, seconds) = (d.pages().len(), d.seconds());
        let dated = d.is_initial() || d.kind == crate::cli::democmd::KIND_CHANGE;
        let date = if d.date.is_empty() && dated { crate::cli::democmd::first_commit_date(root, &rel).unwrap_or_default() } else { d.date };
        out.push(DemoEntry { date, html, summary: d.summary, title: d.title, kind: d.kind, edition: d.edition, change: d.change, story: d.story, built, slides, seconds, about: d.about, credit, broken: false });
    }
    out
}

/// 最初のページ：初めて見る人に、何の資料で、誰向けで、何から読めばよいかを先に伝える。
/// 説明の文は、製品のデモの要約（人に向けて書いたもの）を使う。無ければ、仕様の目的。
/// sdh の用語（工程の名前・ストーリーの書式・変更要求・要判断事項の一覧）と、道具の名前は出さない。
pub fn top_page(s: &Spec) -> String {
    let name = crate::show::system_name(s).unwrap_or_default();
    let ds = demos(&s.root);
    let product = ds.iter().find(|d| d.is_product());
    // 冒頭は、製品の紹介文（製品のデモの about）。無ければ製品のデモの要約、それも無ければ仕様の目的
    let lead = product
        .map(|d| if d.about.trim().is_empty() { d.summary.trim().to_string() } else { d.about.trim().to_string() })
        .filter(|x| !x.is_empty())
        .unwrap_or_else(|| s.context_map.as_ref().map(|m| m.value.purpose.trim().to_string()).unwrap_or_default());
    // 見出しは製品の名前だけ（「〜の資料」は付けない。資料であることは言うまでもないため）
    let title = if name.is_empty() { "この製品".to_string() } else { name.clone() };
    // 紹介文は 1 文ずつ改行して出す（長い 1 段落にしない）
    let lead_html: String = lead.split_inclusive('。').map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| format!("<span style=\"display:block\">{}</span>", esc(x))).collect();
    let who = if name.is_empty() { "この製品".to_string() } else { name.clone() };
    let len = product.filter(|d| d.built).map(|d| format!("（{}）", d.length())).unwrap_or_default();
    let body = format!(
        "<style>main>.notice{{max-width:960px;margin-left:auto;margin-right:auto}}</style><div style=\"max-width:960px;margin:0 auto\"><h1>{}</h1><p class=\"lead\" style=\"font-size:17px;color:var(--fg);line-height:1.9\">{}</p>\
<p class=\"lead\">初めての方は、<b>① デモ → ② 要望 → ③ 設計資料</b> の順に読んでください。</p><div class=\"cards\">\
<a class=\"card\" href=\"/demo/\" style=\"--c:var(--d)\"><div class=\"n\">①</div><h2>デモ（まずここから）</h2><p>{} を実際に動かして見せる、音声付きのスライドです{len}。</p></a>\
<a class=\"card\" href=\"/st/\" style=\"--c:var(--s)\"><div class=\"n\">②</div><h2>要望</h2><p>なぜ作ったのか。使う人が何に困っていて、何ができるようになったかを、まとめています。</p></a>\
<a class=\"card\" href=\"/spec/\" style=\"--c:var(--h)\"><div class=\"n\">③</div><h2>設計資料</h2><p>作り方を書いた設計の資料です。開発者や、設計をレビューする人向けです。</p></a></div></div>",
        esc(&title),
        lead_html,
        esc(&who)
    );
    page(&title, "top", &body)
}

/// 要望（ストーリー）の一覧。
pub fn stories_page(s: &Spec) -> String {
    let (results, when) = receipt_results(&s.root);
    let name = crate::show::system_name(s).unwrap_or_else(|| "この製品".to_string());
    let mut body = format!(
        "<div class=\"read\"><h1>要望</h1><p class=\"lead\">{} を作るきっかけになった要望です。<br>使う人が、何に困っていて、何をしたいと思ったのかを書いています。<br>要望を選ぶと、何ができるようになったかを読めます。</p>",
        esc(&name)
    );
    if s.stories.is_empty() {
        body += "<div class=\"box mute\">要望はまだありません</div>";
    }
    if !s.stories.is_empty() {
        body += &old_results_note(&s.root, &when);
    }
    body += "<div class=\"cards one\">";
    for st in &s.stories {
        let v = &st.value;
        let feats: Vec<&spec::Feature> = s.features.iter().map(|f| &f.value).filter(|f| f.stories.contains(&v.id)).collect();
        let acs: Vec<&String> = feats.iter().flat_map(|f| f.acceptance.iter().map(|a| &a.id)).collect();
        body += &format!(
            "<a class=\"card\" href=\"/st/{}\"><h2>{}</h2><div>{}</div><p style=\"margin-top:10px\"><span class=\"tag\">できるようになったこと {} 件</span><span class=\"tag\">{}</span></p></a>",
            crate::show::url_path(&v.id),
            esc(&story_title(v)),
            sentence(v),
            feats.len(),
            tested(&results, acs.iter().copied())
        );
    }
    body += "</div>";
    if !s.stories.is_empty() {
        let ids: Vec<String> = s.stories.iter().map(|x| x.value.id.clone()).collect();
        body += "<h2>要望と、できるようになったことの対応</h2>";
        body += &crate::show::story_figure(s, &ids, &results);
    }
    let loose: Vec<String> = s.features.iter().filter(|f| f.value.stories.is_empty()).map(|f| f.value.title.clone()).collect();
    if !loose.is_empty() {
        body += &format!("<h2>どの要望にも対応していない機能</h2><div class=\"box\">{}</div>", loose.iter().map(|l| esc(l)).collect::<Vec<_>>().join("<br>"));
    }
    body += "</div>";
    page("要望", "story", &body)
}

fn state_label(s: &Spec, bundle: &str, version: &str) -> String {
    let ev = signoff::evaluate(s, bundle, version);
    let by = ev.record.as_ref().filter(|_| ev.status == signoff::VALID).map(|r| if r.by == signoff::PANEL_BY { "（AI の合議）".to_string() } else { String::new() }).unwrap_or_default();
    format!("{}{by}", crate::show::signoff_tag(signoff::kind_text(&ev.kind), &ev.status))
}

/// ストーリー 1 つ：どう解決したか。
pub fn story_page(s: &Spec, version: &str, id: &str) -> (u16, String) {
    let Some(st) = s.stories.iter().find(|x| x.value.id == id) else {
        return (404, page("要望", "story", &format!("<p>{} はありません。<a href=\"/st/\">要望の一覧へ</a></p>", esc(id))));
    };
    let v = &st.value;
    let (results, when) = receipt_results(&s.root);
    let feats: Vec<&spec::Feature> = s.features.iter().map(|f| &f.value).filter(|f| f.stories.contains(&v.id)).collect();
    let changes: Vec<&spec::Change> = s.changes.iter().map(|c| &c.value).filter(|c| c.story == v.id).collect();
    // ---- 初めて読む人のところ：要望 → デモ → できるようになったこと ----
    let mut body = format!("<div class=\"read\"><p><a href=\"/st/\">← 要望の一覧</a></p><h1>{}</h1><div class=\"box story\">{}</div>", esc(&story_title(v)), sentence(v));
    let (all, rows) = ordered_demos(s);
    let (mut now, mut more): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
    for r in &rows {
        if let TreeRow::Story { id, latest, initial, changes } = r
            && id == &v.id
        {
            now.extend(latest);
            more.extend(history(&all, *initial, changes));
        }
    }
    for i in now {
        body += &format!("<a class=\"go\" href=\"/demo/#{}\">▶ どう動くかを、デモで見る</a>", esc(&demo_key(&all[i])));
    }
    body += "<h2>できるようになったこと</h2>";
    // デモのある変更は、下の「これまでの変更」に出す（同じものを 2 か所に並べない）
    let plain: Vec<&&spec::Change> = changes.iter().filter(|c| !more.iter().any(|i| all[*i].change == c.id)).collect();
    if feats.is_empty() && changes.is_empty() {
        body += "<div class=\"box mute\">まだ作っていません</div>";
    } else if feats.is_empty() && plain.is_empty() {
        body += "<p class=\"mute\">下の「これまでの変更」を見てください。</p>";
    } else {
        if !feats.is_empty() {
            body += &old_results_note(&s.root, &when);
        }
        body += "<ul class=\"done\">";
        for f in &feats {
            body += &format!("<li><b>{}</b><br><span class=\"mute\">{}</span></li>", esc(&f.title), tested(&results, f.acceptance.iter().map(|a| &a.id)));
        }
        for c in &plain {
            body += &format!("<li><b>{}</b><br><span class=\"mute\">後から変えたこと</span></li>", esc(&c.title));
        }
        body += "</ul>";
    }
    if !more.is_empty() {
        let items: Vec<String> = more.iter().map(|i| format!("<a class=\"dt-past-a\" href=\"/demo/#{}\">{}▶ {}</a>", esc(&demo_key(&all[*i])), date_html(&all[*i]), esc(history_title(&all[*i])))).collect();
        body += &format!("<h2>これまでの変更（新しい順）</h2><div class=\"dt-hist\">{}</div>", fold_history(&items));
    }
    body += "<h2>図で見る</h2>";
    body += &crate::show::story_figure(s, std::slice::from_ref(&v.id), &results);
    // ---- 開発者のところ：番号・要求・テストの結果・決めたことの記録 ----
    body += &format!("<details class=\"dev\"><summary>開発者向けの詳しい情報</summary><p class=\"mute\">仕様の番号・要求・テストの結果と、作りながら決めたことの記録です。ここでは、要望を「ストーリー」、テストで確認する条件を「受入基準」と呼びます。この要望の番号は {} です。</p>", esc(&v.id));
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
    if !v.questions.is_empty() {
        body += &format!("<details class=\"box\"><summary><b>作りながら決めたこと（質問と答え {} 件）</b></summary><table><tr><th>質問</th><th>答え</th></tr>", v.questions.len());
        for q in &v.questions {
            body += &format!("<tr><td>{}</td><td>{}</td></tr>", esc(&q.q), esc(&q.a));
        }
        body += "</table></details>";
    }
    if let Some(t) = crate::cli::storycmd::tree_text(s, &v.id, 2) {
        let t = t.replace("。--depth を増やすと出る", "");
        body += &format!("<details class=\"box\"><summary><b>ストーリーから機能・要求への関連</b></summary><pre>{}</pre></details>", esc(&t));
    }
    body += "</details></div>";
    (200, page(&story_title(v), "story", &body))
}

/// デモ：上にデモの木、下に選んだデモ 1 本のスライド（sdh demo が作った HTML。読み上げ付き）。
/// 木の項目を押すと、下のスライドが替わる。選んだデモは URL の # に入れる（共有すると同じデモが開く）。
/// スライドの中の「このストーリーのデモを詳しく見る」は、木の選択もそのストーリーへ移す（postMessage）。
pub fn demo_page(s: &Spec) -> String {
    let (ds, rows) = ordered_demos(s);
    let name = crate::show::system_name(s).unwrap_or_else(|| "この製品".to_string());
    let mut body = format!("<div style=\"max-width:960px;margin:0 auto\"><h1>デモ</h1><p class=\"lead\">{} を実際に動かして、音声付きのスライドで紹介します。<br>見たい紹介を押すと、このページの下で再生が始まります。</p>", esc(&name));
    if ds.is_empty() {
        body += "<div class=\"box mute\">デモはまだありません（検証まで済むと、AI が demo/ に作ります）</div>";
        return page("デモ", "demo", &body);
    }
    body += &demo_tree(s, &ds, &rows);
    let credits: std::collections::BTreeSet<&str> = ds.iter().map(|d| d.credit.as_str()).filter(|c| !c.is_empty()).collect();
    if !ds.iter().any(|d| d.built) {
        return page("デモ", "demo", &(body + "</div>"));
    }
    let credits = credits.into_iter().map(esc).collect::<Vec<_>>().join("・");
    body += &format!(
        "<section class=\"dplay\" aria-live=\"polite\"><h2 id=\"dp-title\"></h2><p id=\"dp-sum\" class=\"mute\"></p><iframe id=\"player\" aria-label=\"デモの再生\" allow=\"autoplay\" data-src0=\"/demo/{}\"></iframe><p class=\"mute\">Space で再生・一時停止（止めた所から再開します）。← → で前後のセリフ、↑ ↓ で前後のスライド。読み上げは {credits}。</p></section></div>",
        ds.iter().find(|d| d.built).map(|d| esc(&d.html)).unwrap_or_default()
    );
    body += r#"<script>(function(){var f=document.getElementById('player'),bs=[].slice.call(document.querySelectorAll('.dt-item[data-src]')),t=document.getElementById('dp-title'),sm=document.getElementById('dp-sum');
function pick(key,scroll){var b=bs.filter(function(x){return x.dataset.key===key})[0]||bs[0];if(!b)return;bs.forEach(function(x){x.setAttribute('aria-pressed',x===b)});
const same=f.getAttribute('src')===b.dataset.src;if(!same)f.setAttribute('src',b.dataset.src);if(scroll){const go=()=>{try{f.focus();f.contentWindow.postMessage({sdhPlay:1},'*')}catch(e){}};if(same)go();else f.addEventListener('load',go,{once:true});}for(let p=b.parentElement;p;p=p.parentElement)if(p.tagName==='DETAILS')p.open=true;const dd=b.querySelector('.dt-d');t.textContent=b.querySelector('.dt-t').textContent+(dd?'（'+dd.textContent+'）':'');sm.innerHTML=b.querySelector('.dt-s').innerHTML;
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
    for pat in ["demo/*.html", "demo/audio/*/*.mp3", "demo/audio/*/*.wav", "demo/assets/*", "demo/assets/*/*", "demo/assets/*/*/*"] {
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
        // 「？ 見方」の案内も、1 回だけ入る
        assert_eq!(h.matches("window.__sdhGuide=1").count(), 1, "{h}");
        assert!(h.find("window.__sdhGuide=1") < h.find("</body>"), "{h}");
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
        assert!(list.contains("href=\"/st/STORY-0001\"") && list.contains("期限切れを見たい") && list.contains("できるようになったこと 1 件"), "{list}");
        let (code, one) = story_page(&s, "0.6.0", "STORY-0001");
        assert_eq!(code, 200);
        for want in ["使う人</span><span>司書", "休館日は", "FEAT-0001 一覧", "AC-0001-01", "貸出（a）", "/demo/#story-STORY-0001\">▶ どう動くかを、デモで見る", "/demo/#story-STORY-0001-initial\">", "▶ 最初に作ったときの版", "関連"] {
            assert!(one.contains(want), "{want} がありません：{one}");
        }
        // 初めて読む人のところ（開発者向けの折りたたみより前）には、前に指摘された言い方・番号・専門用語を出さない
        let text = |h: &str| regex::Regex::new(r"(?s)<style.*?</style>|<script.*?</script>|<template.*?</template>|<[^>]+>").unwrap().replace_all(h, " ").into_owned();
        let reader = text(one.split("<details class=\"dev\">").next().unwrap());
        for (name, t) in [("トップ", text(&top)), ("要望の一覧", text(&list)), ("要望", reader), ("デモ", text(&demo_page(&s)))] {
            for bad in ["誰として", "何をしたい・", "なぜなら", "ストーリー", "受入基準", "機能仕様", "業務の区切り", "受領証", "要判断事項の一覧", "FEAT-", "STORY-0001 ", "AC-0001", "sdh", "出来上がったもの", "道具", "依頼"] {
                assert!(!t.contains(bad), "{name}に「{bad}」が出ています：{t}");
            }
        }
        assert_eq!(story_page(&s, "0.6.0", "STORY-9999").0, 404);
        // 今のコミットのものでない結果を出すときは、いつの、どのコミットの結果かを、一覧にも要望のページにも書く
        assert!(!list.contains("まだ確認していません"), "結果が無いときは断り書きを出さない：{list}");
        let rc = crate::attest::Receipt { commit: "0123456789abcdef".into(), format: "sdh/attest@1".into(), at: "2026-12-22T10:00:00Z".into(), results: [("AC-0001-01".to_string(), "pass".to_string())].into(), ..Default::default() };
        crate::attest::save(root, &rc).unwrap();
        for h in [stories_page(&s), story_page(&s, "0.6.0", "STORY-0001").1.split("<details class=\"dev\">").next().unwrap().to_string()] {
            assert!(h.contains("テスト 1 件すべて合格") && h.contains("2026 年 12 月 22 日に確認したとき（コミット 0123456789）"), "{h}");
        }
        let demo = demo_page(&s);
        // まだ作っていないデモは押せない。再生の枠も出さない
        assert!(!demo.contains("data-src=\"/demo/") && demo.contains(" disabled") && demo.contains("まだ作られていません") && !demo.contains("<iframe"), "{demo}");
        for f in ["product", "story-STORY-0001", "story-STORY-0001-initial"] {
            w(&format!("demo/{f}.html"), "<html></html>");
        }
        w("demo/story-STORY-0001-initial.yaml", "format: sdh/demo@1\nkind: story\nedition: initial\nstory: STORY-0001\ntitle: 最初の一覧\nvoice: { speaker: \"3\", credit: \"VOICEVOX:ずんだもん\" }\nscenes:\n  - { title: a, narration: b }\n");
        let demo = demo_page(&s);
        assert!(demo.contains("data-src=\"/demo/product.html\"") && !demo.contains("まだ作られていません"), "{demo}");
        assert!(demo.contains("読み上げは VOICEVOX:ずんだもん・VOICEVOX:四国めたん。"), "使った声をすべて出す：{demo}");
        // 木：製品 → ストーリー → 最初の版。木の下に、選んだデモ 1 本を流す枠が 1 つだけある（スライドごとの一覧は出さない）
        let tree = &demo[demo.find("class=\"dtree\"").unwrap()..];
        let (p, l, i) = (tree.find("data-key=\"product\"").unwrap(), tree.find("data-key=\"story-STORY-0001\"").unwrap(), tree.find("data-key=\"story-STORY-0001-initial\"").unwrap());
        assert!(p < l && l < i, "{tree}");
        assert!(demo.find("class=\"dtree\"").unwrap() < demo.find("id=\"player\"").unwrap(), "木が上、再生が下");
        assert_eq!(demo.matches("<iframe").count(), 1, "{demo}");
        assert!(!demo.contains("場面"), "スライドを「場面」と呼ばない：{demo}");
        // 区分は平易な言葉で（sdh の用語を出さない）。要望のカードの見出しはストーリーの名前。枚数と長さも出る
        assert!(demo.contains("全体の紹介") && demo.contains("要望ごとの紹介") && demo.contains(">期限切れ<") && demo.contains("スライド 4 枚"), "{demo}");
        assert!(!demo.contains("製品のデモ") && !demo.contains("木から") && !demo.contains("章から"), "{demo}");
        // 読めない台本は、「まだありません」にせず、誤りがあると伝える
        w("demo/story-STORY-0001.yaml", "scenes: [\n");
        let demo = demo_page(&s);
        assert!(demo.contains("台本に誤りがあり、再生できません") && !demo.contains("紹介のスライドは、まだありません"), "{demo}");
        // 不合格・未実行があるとき、一覧と図で同じ文を使う
        assert_eq!(crate::show::tested_text(13, 1, 16), "テスト 16 件のうち 13 件が合格（不合格 1 件・まだ確認していない 2 件）");
    }

    #[test]
    fn history_is_folded() {
        let e = |change: &str, date: &str, edition: &str| DemoEntry {
            html: String::new(), summary: String::new(), title: change.into(), kind: if edition.is_empty() { "change" } else { "story" }.into(), edition: edition.into(),
            change: change.into(), story: String::new(), built: true, about: String::new(), slides: 1, seconds: 1, date: date.into(),
            ..Default::default()
        };
        // 新しい順。日付の無いもの（まだコミットしていない）が先頭、最初の版が最後
        let ds = vec![e("", "2026-12-21", "initial"), e("C1", "2027-01-10", ""), e("C2", "2027-03-01", ""), e("C3", "", "")];
        assert_eq!(history(&ds, Some(0), &[(1, true), (2, true), (3, false)]), vec![3, 2, 1, 0]);
        assert_eq!(history_title(&ds[0]), "最初に作ったときの版");
        assert!(date_html(&ds[1]).contains("2027 年 1 月 10 日") && date_html(&ds[3]).is_empty());
        let items = |n: usize| (0..n).map(|i| format!("[{i}]")).collect::<Vec<_>>();
        assert_eq!(fold_history(&items(3)), "[0][1][2]", "3 件までは畳まない");
        let h = fold_history(&items(10));
        assert!(h.starts_with("[0][1][2]<details") && h.contains("（あと 7 件）</summary>[3][4][5][6][7]<details") && h.contains("（あと 2 件）</summary>[8][9]</details></details>"), "{h}");
    }

    #[test]
    fn demo_file_stays_inside_demo() {
        let root = Path::new(".");
        assert!(demo_file(root, "../Cargo.toml").is_none());
        assert!(demo_file(root, "/etc/passwd").is_none());
        assert!(demo_file(root, "full.yaml").is_none(), "台本の YAML は返さない");
    }
}
