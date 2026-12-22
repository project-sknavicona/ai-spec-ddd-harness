//! ストーリーとデモの動く図（sdh explain の入口のページ）。設計書の図と同じ部品（interact）で作る：
//! 層のボタンと「▶ 順に見せる」、触れた所の説明、押したときの読み上げ（VOICEVOX）、操作の効果音。
//!
//! - ストーリーの図：ストーリー → 応える機能 → 機能が動く業務の区切り → 確かめ（受入基準の結果・変更要求）を、4 つの層で見せる。
//!   ストーリー 1 つのページでも、一覧のページ（全部のストーリー）でも同じ図を使う。
//! - デモの図：デモの一覧 → デモごとの場面を、2 つの層で見せる。場面の説明は、台本の字幕を読み上げる。
//!
//! 入力（仕様・台本・受領証の結果）だけで決まる。

use std::collections::{BTreeMap, BTreeSet};

use super::html::escape as esc;
use super::interact::{Fig, line, render, span};
use crate::spec::{Feature, Spec, Story};

/// ストーリーと図の色（設計書の色の変数に合わせ、ストーリー・機能・区切り・変更を分ける）。
pub(super) const CSS: &str = r#"
.sfig{display:grid;grid-template-columns:minmax(0,1.1fr) minmax(0,1.2fr) minmax(0,.9fr);gap:14px;align-items:start}
@media (max-width:900px){.sfig{grid-template-columns:1fr}}
.sfig-h{font-size:12px;font-weight:700;color:var(--mut);letter-spacing:.06em;margin:0 0 6px}
.sfig-col{display:flex;flex-direction:column;gap:8px;min-width:0}
.sfig-b{border:1.5px solid var(--line);border-radius:10px;background:var(--card);padding:8px 11px;line-height:1.55;position:relative}
.sfig-b small{display:block;color:var(--mut);font-size:12px}
.sfig-s{border-left:5px solid #2f8f6f}
.sfig-s .w{font-size:12px;color:var(--mut);margin-right:4px}
.sfig-f{border-left:5px solid var(--acc)}
.sfig-c{border-left:5px solid #b8643f}
.sfig-x{border-left:5px solid #8a4b00;border-style:dashed}
.sfig-r{display:inline-block;margin-top:4px;font-size:12px;font-weight:700;border-radius:999px;padding:0 8px;background:var(--okbg);color:var(--ok)}
.sfig-r.bad{background:var(--warnbg);color:var(--warn)}.sfig-r.none{background:var(--ex);color:var(--mut)}
.sfig-ar{color:var(--mut);font-size:12px}
.dfig{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.6fr);gap:14px;align-items:start}
@media (max-width:900px){.dfig{grid-template-columns:1fr}}
.dfig-d{border-left:5px solid #b8643f;cursor:pointer}
.dfig-sc{display:flex;flex-wrap:wrap;gap:6px}
.dfig-sc a{border:1.5px solid var(--line);border-radius:8px;background:var(--card);padding:4px 9px;font-size:13px;color:inherit;text-decoration:none}
.dfig-sc a b{color:#b8643f;margin-right:4px}
h2 .sub{font-size:14px;font-weight:400;color:var(--mut);margin-left:10px}
.dsc{display:grid;grid-template-columns:minmax(0,1fr);gap:10px}
.dsc-ws{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:10px}
.dsc-w{position:relative;border:1.5px solid var(--line);border-radius:10px;background:var(--card);padding:8px}
.dsc-w figcaption{font-size:12px;color:var(--mut);margin-top:4px}
.dsc-tag{position:absolute;top:-9px;left:10px;background:#b8643f;color:#fff;font-size:12px;font-weight:700;border-radius:10px;padding:0 8px}
.dsc-if{width:100%;height:240px;border:0;background:#fff;border-radius:6px;pointer-events:none}
.dsc-img{width:100%;max-height:320px;object-fit:contain;background:#fff;border-radius:6px}
.dsc-term{margin:0;background:#1c1f24;color:#d8dee9;border-radius:6px;padding:10px 12px;font:13px/1.55 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap;overflow:auto}
.dsc-term .cmd{color:#a3e6c8}
.dsc-p{margin:0;padding-left:0;list-style:none;display:flex;flex-direction:column;gap:6px}
.dsc-p li{border:1.5px solid var(--line);border-left:5px solid #b8643f;border-radius:8px;background:var(--card);padding:6px 10px}
.dsc-p li b{color:#b8643f;margin-right:6px}
.dsc-story{border-left:4px solid #2f8f6f;padding-left:10px;color:var(--fg)}.dsc-chap{margin:28px 0 8px;padding:12px 16px;border-left:6px solid #b8643f;background:var(--card);border-radius:8px}.dsc-chap small{color:#b8643f;font-weight:700}.dsc-chap h3{margin:2px 0 6px}.dsc-chap p{margin:4px 0}.dsc-more{font-size:13px;color:var(--mut)}
"#;

/// 設計書と同じ外枠（色・字・動く図の部品）のページ。extra_css はページの側の飾り。
pub fn story_page_shell(title: &str, extra_css: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{}{}{CSS}{extra_css}</style></head><body><main class=\"solo\">{body}<footer>sdh explain</footer></main><script>{}</script></body></html>\n",
        esc(title),
        super::html::CSS,
        super::interact::FIG_CSS,
        super::interact::FIG_JS
    )
}

/// 受入基準の結果の数え。
struct Count {
    pass: usize,
    fail: usize,
    all: usize,
}

fn count(f: &Feature, results: &BTreeMap<String, String>) -> Count {
    let r = |a: &str| results.get(a).map(String::as_str).unwrap_or("");
    Count { pass: f.acceptance.iter().filter(|a| r(&a.id) == "pass").count(), fail: f.acceptance.iter().filter(|a| r(&a.id) == "fail").count(), all: f.acceptance.len() }
}

fn ctx_title(s: &Spec, c: &str) -> String {
    s.context_map.as_ref().and_then(|m| m.value.contexts.iter().find(|x| x.name == c)).map(|x| if x.title.is_empty() { x.name.clone() } else { x.title.clone() }).unwrap_or_else(|| c.to_string())
}

fn feature_contexts(f: &Feature) -> BTreeSet<String> {
    f.requirements.iter().filter_map(|r| r.touches.as_ref()).map(|t| t.context.clone()).filter(|c| !c.is_empty()).collect()
}

fn story_name(st: &Story) -> String {
    if st.title.is_empty() { st.want.clone() } else { st.title.clone() }
}

/// ストーリーの図。stories はストーリーの ID（1 つならそのページ、全部なら一覧）。results は受入基準の結果。
pub fn story_figure(s: &Spec, stories: &[String], results: &BTreeMap<String, String>) -> String {
    let sts: Vec<&Story> = stories.iter().filter_map(|id| s.stories.iter().find(|x| &x.value.id == id).map(|x| &x.value)).collect();
    if sts.is_empty() {
        return String::new();
    }
    let ids: BTreeSet<&str> = sts.iter().map(|x| x.id.as_str()).collect();
    let feats: Vec<&Feature> = s.features.iter().map(|f| &f.value).filter(|f| f.stories.iter().any(|x| ids.contains(x.as_str()))).collect();
    let changes: Vec<&crate::spec::Change> = s.changes.iter().map(|c| &c.value).filter(|c| ids.contains(c.story.as_str())).collect();
    let mut ctxs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in &feats {
        for c in feature_contexts(f) {
            ctxs.entry(c).or_default().push(f.id.clone());
        }
    }
    let mut tpls: Vec<(String, String)> = vec![];
    // 1 列目：ストーリー
    let mut col1 = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\">ストーリー</div>");
    for st in &sts {
        let fs: Vec<&&Feature> = feats.iter().filter(|f| f.stories.contains(&st.id)).collect();
        let rel: Vec<String> = fs.iter().map(|f| format!("f:{}", f.id)).chain(changes.iter().filter(|c| c.story == st.id).map(|c| format!("x:{}", c.id))).collect();
        col1 += &format!(
            "<div class=\"sfig-b sfig-s\" data-l=\"1\" data-k=\"s:{} {}\"><b>{}</b><div><span class=\"w\">誰として</span>{}</div><div><span class=\"w\">何をしたい</span>{}</div><div><span class=\"w\">なぜなら</span>{}</div></div>",
            esc(&st.id),
            esc(&rel.join(" ")),
            esc(&story_name(st)),
            esc(&st.who),
            esc(&st.want),
            esc(&st.so_that)
        );
        let qs = if st.questions.is_empty() { String::new() } else { line(s, &format!("進める中で人に聞いたこと：{} 件", st.questions.len()), &format!("進める中で、人に{}件聞きました。", st.questions.len())) };
        tpls.push((
            format!("s:{}", st.id),
            format!(
                "<div class=\"ist\">ストーリー {}</div>{}{}{}{}{}",
                esc(&st.id),
                line(s, &format!("<b>{}</b>として", esc(&st.who)), &format!("{}として。", st.who)),
                line(s, &format!("<b>{}</b>", esc(&st.want)), &format!("{}。", st.want.trim_end_matches('。'))),
                line(s, &format!("なぜなら、{}", esc(&st.so_that)), &format!("なぜなら、{}。", st.so_that.trim_end_matches('。'))),
                qs,
                line(s, &format!("応える機能：{} 件", fs.len()), &format!("このストーリーには、{}件の機能で応えました。", fs.len()))
            ),
        ));
    }
    col1 += "</div>";
    // 2 列目：機能（と、層 4 で受入基準の結果）
    let mut col2 = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"2\">応える機能</div>");
    for f in &feats {
        let c = count(f, results);
        let (cls, warn) = if c.fail > 0 { ("bad", " data-warn") } else if c.all > 0 && c.pass == c.all { ("", "") } else { ("none", "") };
        let rel: Vec<String> = f.stories.iter().filter(|x| ids.contains(x.as_str())).map(|x| format!("s:{x}")).chain(feature_contexts(f).into_iter().map(|c| format!("c:{c}"))).collect();
        col2 += &format!(
            "<div class=\"sfig-b sfig-f\" data-l=\"2\" data-k=\"f:{} {}\"{warn}><small>{}</small><b>{}</b><br><span class=\"sfig-r {cls}\" data-l=\"4\">受入基準 {} / {} 通過</span></div>",
            esc(&f.id),
            esc(&rel.join(" ")),
            esc(&f.id),
            esc(&f.title),
            c.pass,
            c.all
        );
        let cs: Vec<String> = feature_contexts(f).iter().map(|c| ctx_title(s, c)).collect();
        let result = if c.all == 0 {
            line(s, "受入基準はまだありません。", "受入基準は、まだありません。")
        } else if c.fail > 0 {
            line(s, &format!("受入基準 {} 件のうち、<b>{} 件が失敗</b>しています。", c.all, c.fail), &format!("受入基準{}件のうち、{}件が失敗しています。", c.all, c.fail))
        } else {
            line(s, &format!("受入基準 {} 件のうち、{} 件がテストで通っています。", c.all, c.pass), &format!("受入基準{}件のうち、{}件がテストで通っています。", c.all, c.pass))
        };
        tpls.push((
            format!("f:{}", f.id),
            format!(
                "<div class=\"ist\">機能 {}</div>{}{}{}{}",
                esc(&f.id),
                line(s, &format!("<b>{}</b>", esc(&f.title)), &format!("{}。", f.title)),
                if f.purpose.is_empty() { String::new() } else { line(s, &format!("何のために：{}", esc(&f.purpose)), &format!("何のためかというと、{}。", f.purpose.trim_end_matches('。'))) },
                line(s, &format!("要求 {} 件。動く業務の区切り：{}", f.requirements.len(), esc(&cs.join("・"))), &format!("要求は{}件で、{}で動きます。", f.requirements.len(), cs.join("と"))),
                result
            ),
        ));
    }
    if feats.is_empty() {
        col2 += "<div class=\"sfig-b\" data-l=\"2\"><small>まだ機能仕様につながっていません</small></div>";
    }
    col2 += "</div>";
    // 3 列目：業務の区切りと、変更要求
    let mut col3 = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"3\">業務の区切り</div>");
    for (c, fs) in &ctxs {
        let rel: Vec<String> = fs.iter().map(|f| format!("f:{f}")).collect();
        col3 += &format!("<div class=\"sfig-b sfig-c\" data-l=\"3\" data-k=\"c:{} {}\"><b>{}</b><small>{}</small></div>", esc(c), esc(&rel.join(" ")), esc(&ctx_title(s, c)), esc(c));
        tpls.push((
            format!("c:{c}"),
            format!(
                "<div class=\"ist\">業務の区切り</div>{}{}",
                line(s, &format!("<b>{}</b>", esc(&ctx_title(s, c))), &format!("{}。", ctx_title(s, c))),
                line(s, &format!("ここで動く機能：{} 件（{}）", fs.len(), esc(&fs.join("・"))), &format!("ここで、{}件の機能が動きます。", fs.len()))
            ),
        ));
    }
    if !changes.is_empty() {
        col3 += "<div class=\"sfig-h\" data-l=\"4\">変更要求</div>";
    }
    for ch in &changes {
        col3 += &format!("<div class=\"sfig-b sfig-x\" data-l=\"4\" data-k=\"x:{} s:{}\"><small>{}</small><b>{}</b></div>", esc(&ch.id), esc(&ch.story), esc(&ch.id), esc(&ch.title));
        tpls.push((
            format!("x:{}", ch.id),
            format!(
                "<div class=\"ist\">変更要求 {}</div>{}{}{}",
                esc(&ch.id),
                line(s, &format!("<b>{}</b>", esc(&ch.title)), &format!("変更要求、{}。", ch.title)),
                line(s, &esc(&ch.rationale), &format!("{}。", ch.rationale.trim_end_matches('。'))),
                line(s, &format!("変える要素：{}", esc(&ch.affects.join("・"))), &format!("変える要素は{}つです。", ch.affects.len()))
            ),
        ));
    }
    col3 += "</div>";
    let (pass, all): (usize, usize) = feats.iter().map(|f| count(f, results)).fold((0, 0), |(p, a), c| (p + c.pass, a + c.all));
    let one = sts.len() == 1;
    let lead = if one { format!("「{}」", story_name(sts[0])) } else { format!("{} つのストーリー", sts.len()) };
    render(Fig {
        layers: vec![
            (
                "ストーリー".into(),
                span(
                    s,
                    &format!("左が{}です。誰として・何をしたい・なぜなら、の 3 つでできています。箱にマウスを載せると説明が出ます。", esc(&lead)),
                    &format!("左が、{}です。誰として、何をしたい、なぜなら、の3つでできています。", lead),
                ),
            ),
            ("機能".into(), span(s, &format!("真ん中が、ストーリーに応える<b>機能 {} 件</b>です。", feats.len()), &format!("真ん中が、ストーリーに応える機能、{}件です。", feats.len()))),
            ("業務の区切り".into(), span(s, &format!("右が、機能が動く<b>業務の区切り {} つ</b>です。", ctxs.len()), &format!("右が、機能が動く業務の区切り、{}つです。", ctxs.len()))),
            (
                "確かめ".into(),
                span(
                    s,
                    &format!("受入基準 {all} 件のうち <b>{pass} 件</b>がテストで通っています。{}", if changes.is_empty() { String::new() } else { format!("変更要求は {} 件です。", changes.len()) }),
                    &format!("受入基準{all}件のうち、{pass}件がテストで通っています。{}", if changes.is_empty() { String::new() } else { format!("変更要求は{}件です。", changes.len()) }),
                ),
            ),
        ],
        bar: String::new(),
        stage: format!("<div class=\"sfig\">{col1}{col2}{col3}</div>"),
        hint: "箱に<b>マウスを載せる</b>と、つながる箱が光り、ここに説明が出ます。<b>押す</b>と説明を止めて読み上げます。「▶ 順に見せる」で、ストーリーから確かめまでを順に説明します。".into(),
        tpls,
        tail: String::new(),
        caption: "ストーリーの図。ストーリー → 応える機能 → 業務の区切り → 確かめ、の順に、図の上のボタンで層を切り替えます。".into(),
        attrs: String::new(),
    })
}

/// デモの画面の写し（台本の screen・before）。
#[derive(Debug, Clone, Default)]
pub struct DemoScreen {
    /// html / terminal / image
    pub kind: String,
    pub body: String,
    /// 画像の場所（demo/ からの相対）
    pub src: String,
    pub caption: String,
}

/// 製品のデモの章 1 つ。
#[derive(Debug, Clone, Default)]
pub struct DemoChapter {
    pub story: String,
    pub title: String,
    /// 誰が、何に困っていたか
    pub narration: String,
}

/// デモの場面 1 つ。
#[derive(Debug, Clone, Default)]
pub struct DemoScene {
    pub title: String,
    /// この場面が説明するストーリー（製品のデモでは章）
    pub story: String,
    pub narration: String,
    pub points: Vec<String>,
    pub screen: Option<DemoScreen>,
    pub before: Option<DemoScreen>,
}

/// デモの図の 1 件（台本から）。
pub struct DemoCard {
    /// demo/ からの HTML の場所
    pub html: String,
    pub title: String,
    pub kind: String,
    /// ストーリーのデモの初期版なら initial
    pub edition: String,
    pub change: String,
    pub story: String,
    pub summary: String,
    pub scenes: Vec<DemoScene>,
    /// 製品のデモの章
    pub chapters: Vec<DemoChapter>,
}

fn demo_kind(d: &DemoCard) -> String {
    crate::cli::democmd::kind_label(&d.kind, &d.edition, &d.change)
}

/// デモの図：デモの一覧 → 場面。デモの箱を押すと、そのデモの説明（節）へ移る。
pub fn demo_figure(s: &Spec, ds: &[DemoCard]) -> String {
    if ds.is_empty() {
        return String::new();
    }
    let mut left = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\">デモ</div>");
    let mut right = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"2\">場面</div>");
    let mut tpls = vec![];
    for (i, d) in ds.iter().enumerate() {
        let kind = demo_kind(d);
        let story = s.stories.iter().find(|x| x.value.id == d.story).map(|x| story_name(&x.value)).unwrap_or_default();
        let scene_keys: Vec<String> = (0..d.scenes.len()).map(|j| format!("p:{i}:{j}")).collect();
        left += &format!(
            "<div class=\"sfig-b dfig-d\" data-l=\"1\" data-demo=\"#demo-{i}\" data-k=\"d:{i} {}\"><small>{}</small><b>{}</b><br><span class=\"sfig-r none\">場面 {}</span></div>",
            scene_keys.join(" "),
            esc(&kind),
            esc(&d.title),
            d.scenes.len()
        );
        tpls.push((
            format!("d:{i}"),
            format!(
                "<div class=\"ist\">{}</div>{}{}{}{}",
                esc(&kind),
                line(s, &format!("<b>{}</b>", esc(&d.title)), &format!("{}。", d.title)),
                if d.summary.is_empty() { String::new() } else { line(s, &esc(&d.summary), &d.summary) },
                if story.is_empty() { String::new() } else { line(s, &format!("ストーリー：{}", esc(&story)), &format!("ストーリー、{}、に応えるデモです。", story)) },
                line(s, &format!("場面 {} つ。押すと、このデモの説明へ移ります。", d.scenes.len()), &format!("場面は{}つです。押すと、このデモの説明へ移ります。", d.scenes.len()))
            ),
        ));
        right += &format!("<div class=\"sfig-b\" data-l=\"2\"><small>{}</small><div class=\"dfig-sc\">", esc(&d.title));
        for (j, sc) in d.scenes.iter().enumerate() {
            right += &format!("<a href=\"#demo-{i}-{j}\" data-l=\"2\" data-k=\"p:{i}:{j} d:{i}\"><b>{}</b>{}</a>", j + 1, esc(&sc.title));
            tpls.push((
                format!("p:{i}:{j}"),
                format!("<div class=\"ist\">{} の場面 {}</div>{}{}", esc(&d.title), j + 1, line(s, &format!("<b>{}</b>", esc(&sc.title)), &format!("場面{}、{}。", j + 1, sc.title)), line(s, &esc(&sc.narration), &sc.narration)),
            ));
        }
        right += "</div></div>";
    }
    left += "</div>";
    right += "</div>";
    render(Fig {
        layers: vec![
            ("デモ".into(), span(s, &format!("左が<b>デモ {} 本</b>です。製品のデモ、ストーリーごとのデモ、変更要求ごとの変更点のデモがあります。", ds.len()), &format!("左が、デモ{}本です。製品のデモ、ストーリーごとのデモ、変更要求ごとの、変更点のデモがあります。", ds.len()))),
            ("場面".into(), span(s, "右が、デモごとの<b>場面</b>です。場面にマウスを載せると、その場面で説明することが出ます。押すと、その場面へ移ります。", "右が、デモごとの場面です。場面にマウスを載せると、その場面で説明することが出ます。")),
        ],
        bar: String::new(),
        stage: format!("<div class=\"dfig\">{left}{right}</div>"),
        hint: "デモや場面に<b>マウスを載せる</b>と、ここに説明が出ます。デモの箱を<b>押す</b>と、そのデモの説明へ移ります。".into(),
        tpls,
        tail: String::new(),
        caption: "デモの図。デモの一覧と、それぞれの場面です。".into(),
        attrs: String::new(),
    })
}

/// 画面の写しを、図の中に描く。key は触れる鍵。
fn screen_html(sc: &DemoScreen, key: &str, label: &str) -> String {
    let tag = if label.is_empty() { String::new() } else { format!("<span class=\"dsc-tag\">{}</span>", esc(label)) };
    let inner = match sc.kind.as_str() {
        "terminal" => {
            let lines: String = sc
                .body
                .lines()
                .map(|l| {
                    let cls = if l.starts_with("$ ") || l.starts_with("> ") { "cmd" } else { "out" };
                    format!("<span class=\"{cls}\">{}</span>\n", if l.is_empty() { " ".into() } else { esc(l) })
                })
                .collect();
            format!("<pre class=\"dsc-term\">{lines}</pre>")
        }
        "image" => format!("<img class=\"dsc-img\" src=\"/demo/{}\" alt=\"{}\">", esc(&sc.src), esc(&sc.caption)),
        _ => format!(
            "<iframe class=\"dsc-if\" sandbox=\"\" loading=\"lazy\" title=\"{}\" srcdoc=\"{}\"></iframe>",
            esc(&sc.caption),
            esc(&format!("<!doctype html><meta charset=\"utf-8\"><style>body{{margin:0;font-family:system-ui,sans-serif}}</style>{}", sc.body))
        ),
    };
    let cap = if sc.caption.is_empty() { String::new() } else { format!("<figcaption>{}</figcaption>", esc(&sc.caption)) };
    format!("<div class=\"dsc-w\" data-l=\"1\" data-k=\"{key}\">{tag}{inner}{cap}</div>")
}

/// デモ 1 本の説明（設計書と同じ読み物の形）。場面ごとに節を立て、画面と要点を動く図にする。
pub fn demo_section(s: &Spec, i: usize, d: &DemoCard) -> String {
    let story = s.stories.iter().find(|x| x.value.id == d.story).map(|x| &x.value);
    let mut out = format!("<section id=\"demo-{i}\"><h2>{}<span class=\"sub\">{}</span></h2>", esc(&d.title), esc(&demo_kind(d)));
    if let Some(st) = story {
        out += &format!(
            "<p class=\"dsc-story\">ストーリー：<b>{}</b>として、<b>{}</b>。なぜなら、{}。</p>",
            esc(&st.who),
            esc(&st.want),
            esc(st.so_that.trim_end_matches('。'))
        );
    }
    if !d.summary.is_empty() {
        out += &format!("<p>{}</p>", esc(&d.summary));
    }
    let mut prev = "";
    let mut chapter_no = 0;
    for (j, sc) in d.scenes.iter().enumerate() {
        if !sc.story.is_empty() && sc.story != prev
            && let Some(c) = d.chapters.iter().find(|c| c.story == sc.story)
        {
            chapter_no += 1;
            let name = s.stories.iter().find(|x| x.value.id == c.story).map(|x| story_name(&x.value)).unwrap_or_else(|| c.story.clone());
            out += &format!(
                "<div class=\"dsc-chap\"><small>第 {chapter_no} 章</small><h3>{}</h3><p>{}</p><p class=\"dsc-more\">ストーリー：{}　<a href=\"#demo-story-{}\">このストーリーのデモを詳しく見る →</a></p></div>",
                esc(&c.title),
                super::interact::line(s, &esc(&c.narration), &c.narration),
                esc(&name),
                esc(&c.story)
            );
        }
        prev = sc.story.as_str();
        out += &format!("<h3 id=\"demo-{i}-{j}\">場面 {}　{}</h3>", j + 1, esc(&sc.title));
        let mut tpls = vec![];
        let mut screens = String::new();
        if let Some(b) = &sc.before {
            let k = format!("b:{i}:{j}");
            screens += &screen_html(b, &k, "前");
            tpls.push((k, format!("{}{}", line(s, "<b>変える前の画面</b>", "変える前の画面です。"), if b.caption.is_empty() { String::new() } else { line(s, &esc(&b.caption), &b.caption) })));
        }
        if let Some(a) = &sc.screen {
            let k = format!("w:{i}:{j}");
            screens += &screen_html(a, &k, if sc.before.is_some() { "後" } else { "" });
            tpls.push((
                k,
                format!(
                    "{}{}",
                    line(s, &format!("<b>{}</b>", if a.caption.is_empty() { "画面".to_string() } else { esc(&a.caption) }), &if a.caption.is_empty() { "この場面の画面です。".to_string() } else { format!("{}。", a.caption) }),
                    line(s, &esc(&sc.narration), &sc.narration)
                ),
            ));
        }
        let mut pts = String::new();
        for (k, p) in sc.points.iter().enumerate() {
            let key = format!("q:{i}:{j}:{k}");
            pts += &format!("<li data-l=\"{}\" data-k=\"{key}\"><b>{}</b> {}</li>", if screens.is_empty() { 1 } else { 2 }, k + 1, esc(p));
            tpls.push((key, format!("<div class=\"ist\">要点 {} / {}</div>{}", k + 1, sc.points.len(), line(s, &esc(p), p))));
        }
        let mut layers = vec![];
        if !screens.is_empty() {
            layers.push(("画面".to_string(), span(s, &esc(&sc.narration), &sc.narration)));
        }
        if !sc.points.is_empty() {
            layers.push((
                "要点".to_string(),
                span(s, &format!("この場面の<b>要点 {} つ</b>です。要点を押すと読み上げます。", sc.points.len()), &format!("この場面の要点は、{}つです。", sc.points.len())),
            ));
        }
        if layers.is_empty() {
            out += &format!("<p>{}</p>", super::interact::line(s, &esc(&sc.narration), &sc.narration));
            continue;
        }
        let stage = format!("<div class=\"dsc\">{}{}</div>", if screens.is_empty() { String::new() } else { format!("<div class=\"dsc-ws\">{screens}</div>") }, if pts.is_empty() { String::new() } else { format!("<ol class=\"dsc-p\">{pts}</ol>") });
        out += &render(Fig {
            layers,
            bar: String::new(),
            stage,
            hint: format!("{}<br><span class=\"ist\">画面や要点に<b>マウスを載せる</b>と説明が出ます。<b>押す</b>と読み上げます。</span>", esc(&sc.narration)),
            tpls,
            tail: String::new(),
            caption: format!("場面 {}：{}", j + 1, esc(&sc.title)),
            attrs: String::new(),
        });
    }
    out + "</section>"
}
