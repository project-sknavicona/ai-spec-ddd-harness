//! ストーリーの動く図（sdh explain の入口のページ）。設計資料の図と同じ部品（interact）で作る：
//! 層のボタンと「▶ 順に見せる」、触れた所の説明、押したときの読み上げ（VOICEVOX）、操作の効果音。
//!
//! - ストーリーの図：ストーリー → 応える機能 → 機能が動く業務の区切り → 確かめ（受入基準の結果・変更要求）を、4 つの層で見せる。
//!   ストーリー 1 つのページでも、一覧のページ（全部のストーリー）でも同じ図を使う。
//!
//! 入力（仕様・台本・受領証の結果）だけで決まる。

use std::collections::{BTreeMap, BTreeSet};

use super::html::escape as esc;
use super::interact::{Fig, line, render, span};
use crate::spec::{Feature, Spec, Story};

/// ストーリーと図の色（設計資料の色の変数に合わせ、ストーリー・機能・区切り・変更を分ける）。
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
h2 .sub{font-size:14px;font-weight:400;color:var(--mut);margin-left:10px}
"#;

/// 設計資料と同じ外枠（色・字・動く図の部品）のページ。extra_css はページの側の飾り。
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
