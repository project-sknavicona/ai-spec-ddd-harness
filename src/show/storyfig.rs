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
.ifig:has(.sfig) .istage{grid-template-columns:1fr}.ifig:has(.sfig) .ipanel{min-height:0}.sfig{display:grid;grid-template-columns:minmax(0,1.1fr) minmax(0,1.2fr) minmax(0,.9fr);gap:14px;align-items:start}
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
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{}{}{CSS}{extra_css}</style></head><body><main class=\"solo\">{body}</main><script>{}</script></body></html>\n",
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

/// テストの結果を、初めて読む人の言葉で言う。要望の一覧・要望のページ・図は、どれもこの文を使う（別に作ると、食い違うため）。
pub fn tested_text(pass: usize, fail: usize, all: usize) -> String {
    let rest = all.saturating_sub(pass + fail);
    match (all, fail) {
        (0, _) => "テストはまだありません".into(),
        (_, 0) if pass == 0 => format!("テスト {all} 件（まだ合格していません）"),
        (_, 0) if pass == all => format!("テスト {all} 件すべて合格"),
        (_, 0) => format!("テスト {all} 件のうち {pass} 件が合格（まだ確認していない {rest} 件）"),
        _ if rest == 0 => format!("テスト {all} 件のうち {pass} 件が合格（不合格 {fail} 件）"),
        _ => format!("テスト {all} 件のうち {pass} 件が合格（不合格 {fail} 件・まだ確認していない {rest} 件）"),
    }
}

fn tested(c: &Count) -> String {
    tested_text(c.pass, c.fail, c.all)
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

/// 図に並べる変更の数の上限。
const MAX_CHANGES: usize = 3;

/// ストーリーの図。stories はストーリーの ID（1 つならそのページ、全部なら一覧）。results は受入基準の結果。
pub fn story_figure(s: &Spec, stories: &[String], results: &BTreeMap<String, String>) -> String {
    let sts: Vec<&Story> = stories.iter().filter_map(|id| s.stories.iter().find(|x| &x.value.id == id).map(|x| &x.value)).collect();
    if sts.is_empty() {
        return String::new();
    }
    let ids: BTreeSet<&str> = sts.iter().map(|x| x.id.as_str()).collect();
    let feats: Vec<&Feature> = s.features.iter().map(|f| &f.value).filter(|f| f.stories.iter().any(|x| ids.contains(x.as_str()))).collect();
    let mut changes: Vec<&crate::spec::Change> = s.changes.iter().map(|c| &c.value).filter(|c| ids.contains(c.story.as_str())).collect();
    // 図に並べるのは、番号の新しい変更だけ（残りは件数だけを出す。図が変更の数だけ縦に伸びないように）
    let all_changes = changes.len();
    changes.sort_by(|a, b| b.id.cmp(&a.id));
    changes.truncate(MAX_CHANGES);
    let mut ctxs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in &feats {
        for c in feature_contexts(f) {
            ctxs.entry(c).or_default().push(f.id.clone());
        }
    }
    let mut tpls: Vec<(String, String)> = vec![];
    // 1 列目：ストーリー
    let mut col1 = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\">要望</div>");
    for st in &sts {
        let fs: Vec<&&Feature> = feats.iter().filter(|f| f.stories.contains(&st.id)).collect();
        let rel: Vec<String> = fs.iter().map(|f| format!("f:{}", f.id)).chain(changes.iter().filter(|c| c.story == st.id).map(|c| format!("x:{}", c.id))).collect();
        col1 += &format!(
            "<div class=\"sfig-b sfig-s\" data-l=\"1\" data-k=\"s:{} {}\"><b>{}</b><div><span class=\"w\">使う人</span>{}</div><div><span class=\"w\">したいこと</span>{}</div><div><span class=\"w\">理由</span>{}</div></div>",
            esc(&st.id),
            esc(&rel.join(" ")),
            esc(&story_name(st)),
            esc(&st.who),
            esc(&st.want),
            esc(&st.so_that)
        );
        let qs = if st.questions.is_empty() { String::new() } else { line(s, &format!("作りながら決めたこと：{} 件", st.questions.len()), &format!("作りながら、{}件のことを決めました。", st.questions.len())) };
        tpls.push((
            format!("s:{}", st.id),
            format!(
                "<div class=\"ist\">要望</div>{}{}{}{}{}",
                line(s, &format!("使う人：<b>{}</b>", esc(&st.who)), &format!("使う人は、{}です。", st.who)),
                line(s, &format!("したいこと：<b>{}</b>", esc(&st.want)), &format!("{}。", st.want.trim_end_matches('。'))),
                line(s, &format!("理由：{}", esc(&st.so_that)), &format!("理由は、{}です。", st.so_that.trim_end_matches('。').trim_end_matches("から"))),
                qs,
                line(s, &format!("できるようになったこと：{} 件", fs.len()), &format!("この要望から、{}件のことができるようになりました。", fs.len()))
            ),
        ));
    }
    col1 += "</div>";
    // 2 列目：機能（と、層 4 で受入基準の結果）
    let mut col2 = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"2\">できるようになったこと</div>");
    for f in &feats {
        let c = count(f, results);
        let (cls, warn) = if c.fail > 0 { ("bad", " data-warn") } else if c.all > 0 && c.pass == c.all { ("", "") } else { ("none", "") };
        let rel: Vec<String> = f.stories.iter().filter(|x| ids.contains(x.as_str())).map(|x| format!("s:{x}")).chain(feature_contexts(f).into_iter().map(|c| format!("c:{c}"))).collect();
        col2 += &format!(
            "<div class=\"sfig-b sfig-f\" data-l=\"2\" data-k=\"f:{} {}\"{warn}><b>{}</b><br><span class=\"sfig-r {cls}\" data-l=\"4\">{}</span></div>",
            esc(&f.id),
            esc(&rel.join(" ")),
            esc(&f.title),
            tested(&c)
        );
        let cs: Vec<String> = feature_contexts(f).iter().map(|c| ctx_title(s, c)).collect();
        let result = line(s, &tested(&c), &format!("{}です。", tested(&c).replace(' ', "")));
        tpls.push((
            format!("f:{}", f.id),
            format!(
                "<div class=\"ist\">できるようになったこと</div>{}{}{}",
                line(s, &format!("<b>{}</b>", esc(&f.title)), &format!("{}。", f.title)),
                line(s, &format!("担当する部分：{}", esc(&cs.join("・"))), &format!("担当するのは、{}です。", cs.join("と"))),
                result
            ),
        ));
    }
    if feats.is_empty() {
        col2 += "<div class=\"sfig-b\" data-l=\"2\"><small>まだ作っていません</small></div>";
    }
    col2 += "</div>";
    // 3 列目：業務の区切りと、変更要求
    let mut col3 = String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"3\">担当する部分</div>");
    for (c, fs) in &ctxs {
        let rel: Vec<String> = fs.iter().map(|f| format!("f:{f}")).collect();
        col3 += &format!("<div class=\"sfig-b sfig-c\" data-l=\"3\" data-k=\"c:{} {}\"><b>{}</b></div>", esc(c), esc(&rel.join(" ")), esc(&ctx_title(s, c)));
        let names: Vec<&str> = feats.iter().filter(|f| fs.contains(&f.id)).map(|f| f.title.as_str()).collect();
        tpls.push((
            format!("c:{c}"),
            format!(
                "<div class=\"ist\">担当する部分（設計資料では「業務の区切り」と呼びます）</div>{}{}",
                line(s, &format!("<b>{}</b>", esc(&ctx_title(s, c))), &format!("{}。", ctx_title(s, c))),
                line(s, &format!("担当していること：{}", esc(&names.join("・"))), &format!("ここで、{}件のことを担当しています。", fs.len()))
            ),
        ));
    }
    if !changes.is_empty() {
        col3 += "<div class=\"sfig-h\" data-l=\"4\">後から変えたこと</div>";
    }
    for ch in &changes {
        col3 += &format!("<div class=\"sfig-b sfig-x\" data-l=\"4\" data-k=\"x:{} s:{}\"><b>{}</b></div>", esc(&ch.id), esc(&ch.story), esc(&ch.title));
        tpls.push((
            format!("x:{}", ch.id),
            format!(
                "<div class=\"ist\">後から変えたこと</div>{}{}",
                line(s, &format!("<b>{}</b>", esc(&ch.title)), &format!("{}。", ch.title)),
                line(s, &esc(&ch.rationale), &format!("{}。", ch.rationale.trim_end_matches('。')))
            ),
        ));
    }
    if all_changes > changes.len() {
        col3 += &format!("<div class=\"sfig-h\" data-l=\"4\">ほかに {} 件</div>", all_changes - changes.len());
    }
    col3 += "</div>";
    let (pass, all): (usize, usize) = feats.iter().map(|f| count(f, results)).fold((0, 0), |(p, a), c| (p + c.pass, a + c.all));
    let one = sts.len() == 1;
    let lead = if one { format!("「{}」", story_name(sts[0])) } else { format!("{} つの要望", sts.len()) };
    render(Fig {
        layers: vec![
            (
                "要望".into(),
                span(
                    s,
                    &format!("左の列が、使う人の要望です。{}について、使う人・したいこと・理由を書いています。", esc(&lead)),
                    &format!("左の列が、使う人の要望です。{}について、使う人、したいこと、理由を書いています。", lead),
                ),
            ),
            ("できること".into(), span(s, &format!("真ん中の列が、要望から<b>できるようになったこと {} 件</b>です。", feats.len()), &format!("真ん中の列が、要望からできるようになったこと、{}件です。", feats.len()))),
            ("担当".into(), span(s, &format!("右の列が、それを<b>担当する部分 {} つ</b>です。製品の中は、役割ごとに分かれています。", ctxs.len()), &format!("右の列が、それを担当する部分、{}つです。製品の中は、役割ごとに分かれています。", ctxs.len()))),
            (
                "テスト".into(),
                span(
                    s,
                    &format!("動きは、テストで確認しています。{all} 件のうち <b>{pass} 件</b>が合格です。{}", if changes.is_empty() { String::new() } else { format!("後から変えたことは {} 件です。", all_changes) }),
                    &format!("動きは、テストで確認しています。{all}件のうち、{pass}件が合格です。{}", if changes.is_empty() { String::new() } else { format!("後から変えたことは{}件です。", all_changes) }),
                ),
            ),
        ],
        bar: String::new(),
        stage: format!("<div class=\"sfig\">{col1}{col2}{col3}</div>"),
        hint: "箱に<b>マウスを載せる</b>と、関連する箱が強調表示され、ここに説明が出ます。<b>押す</b>と、説明が出たままになります。「▶ 順に見せる」を押すと、左から順に説明します。".into(),
        tpls,
        tail: String::new(),
        caption: "左から、要望、できるようになったこと、担当する部分です。".into(),
        attrs: String::new(),
    })
}
