//! 動く図（層の切り替え・触れた所の説明・値の印の動き・音・読み上げ）。
//!
//! 図は、仕様の YAML から sdh が機械的に作る。この部品は、どの図にも同じ形で効く：
//!   - 層：`data-l="n"` の要素は、n 番目の層のボタンを押したときから見える（`data-only` があれば、その層のときだけ）。
//!     層ごとの説明（`data-cap="n"`）を図のすぐ上に 1 つだけ出す。「順に見せる」で 1 層ずつ進む。
//!   - 触れる：`data-k="主キー 関係キー…"` の要素にマウスを載せると、主キーを含む要素と、関係キーが主キーの要素を光らせ、
//!     ほかを薄くする。説明（`<template data-k="主キー">`）を図の横の枠に出す。押すと固定、もう一度押すと外れる。
//!   - 順に光らせる：`data-seq="i"` の要素を、0 から順に光らせる（つまみで行き来できる）。
//!   - 流れ：`script.iflows` の JSON（コンテキストの中心の位置と、流れの手順）で、値の印がコンテキストを渡る様子を動かす。
//!   - 状態：`script.istate` の JSON（状態の位置と操作）で、操作のボタンを押すと玉が状態を移る。
//!   - 音（Web Audio の短い音）と読み上げ（ブラウザーの音声合成）は、図の上のボタンで切り替える（ページをまたいで覚える）。
//!
//! JavaScript が動かないときは、全部の層を重ねて出す（静的な図として読める）。

use super::html::escape as esc;

/// 動く図の中身。
pub(super) struct Fig {
    /// 層（ボタンの名前、層の説明の HTML）。空なら層のボタンを出さない
    pub layers: Vec<(String, String)>,
    /// 図の上に足すボタンなど（流れの選択・再生など）
    pub bar: String,
    /// 図そのもの（SVG か HTML）
    pub stage: String,
    /// 説明の枠に、何も触れていないときに出す文
    pub hint: String,
    /// 主キー → 説明の HTML
    pub tpls: Vec<(String, String)>,
    /// 図の後ろ（JSON など）
    pub tail: String,
    /// 図の下の説明
    pub caption: String,
    /// figure に足す属性
    pub attrs: String,
}

/// 図の読み上げの声（VOICEVOX の話者の番号と、表示する名前）。解説の台本の語り手と同じ声にする。
pub(super) const FIG_SPEAKER: &str = "2";
pub(super) const FIG_CREDIT: &str = "VOICEVOX:四国めたん";

/// 読み違えやすい語の読み（長い語を先に置く）。VOICEVOX は「値」を「ね」と読むことがあるなど、文脈で読みを誤るため、聞かせる文では読みに書き換える。
const READINGS: &[(&str, &str)] = &[
    ("値オブジェクト", "あたいオブジェクト"),
    ("既定値", "きていち"),
    ("初期値", "しょきち"),
    ("最大値", "さいだいち"),
    ("最小値", "さいしょうち"),
    ("数値", "すうち"),
    ("価値", "かち"),
    ("閾値", "しきいち"),
    ("値", "あたい"),
    ("受入基準", "うけいれきじゅん"),
    ("要判断事項", "ようはんだんじこう"),
    ("通しの約束", "とおしのやくそく"),
    ("検査対象外", "けんさたいしょうがい"),
    ("手本コード", "てほんコード"),
    ("目視", "もくし"),
    ("旧版", "きゅうはん"),
    ("1件ずつ", "いっけんずつ"),
    ("下流", "かりゅう"),
];

/// 案件ごとの読み（`.sdh/explain/readings.yaml` の `語: 読み` の行）。台本の say と同じく、英字の語などの読みを書く。
fn project_readings(root: &std::path::Path) -> Vec<(String, String)> {
    use std::sync::{LazyLock, Mutex};
    static CACHE: LazyLock<Mutex<std::collections::BTreeMap<std::path::PathBuf, Vec<(String, String)>>>> = LazyLock::new(|| Mutex::new(Default::default()));
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    c.entry(root.to_path_buf())
        .or_insert_with(|| {
            let text = std::fs::read_to_string(root.join(".sdh/explain/readings.yaml")).unwrap_or_default();
            let mut v: Vec<(String, String)> = text
                .lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .filter_map(|l| l.split_once(':').map(|(a, b)| (a.trim().trim_matches('"').to_string(), b.trim().trim_matches('"').to_string())))
                .filter(|(a, b)| !a.is_empty() && !b.is_empty())
                .collect();
            v.sort_by_key(|(a, _)| std::cmp::Reverse(a.chars().count()));
            v
        })
        .clone()
}

/// 聞かせる文にする。見せる文の書き方（数と単位の間の空き、英字だけの括弧書き、ID、記号）を除き、読み違えやすい語を読みに書き換える。
pub(super) fn spoken(s: &crate::spec::Spec, text: &str) -> String {
    use std::sync::LazyLock;
    static TAG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?s)<[^>]+>").expect("正規表現"));
    static PAREN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"（[\x00-\x7F]*）|\([\x00-\x7F]*\)").expect("正規表現"));
    static ID: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?-u:\b)[A-Z][A-Z0-9]*-[0-9]+(?:-[0-9]+)*(?:-[A-Z][A-Z0-9]*)*(?-u:\b)").expect("正規表現"));
    static GAP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"([^\x00-\x7F]|[0-9])[ \u{a0}\u{3000}]+([^\x00-\x7F]|[0-9])").expect("正規表現"));
    static SP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\s+").expect("正規表現"));
    let t = super::html::unescape(&TAG.replace_all(text, " "));
    let t = PAREN.replace_all(&t, "");
    // コードの名前（koya.workdir・cmd/koya など）は読み上げない。コードの名前を並べた括弧は、括弧ごと除く
    static CODE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"[A-Za-z0-9_-]+(?:[./][A-Za-z0-9_*{}-]+)+/?").expect("正規表現"));
    static CODE_PAREN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"（[^（）]*）").expect("正規表現"));
    let t = CODE_PAREN.replace_all(&t, |c: &regex::Captures| if CODE.is_match(&c[0]) { String::new() } else { c[0].to_string() });
    let t = CODE.replace_all(&t, "");
    let t = ID.replace_all(&t, "");
    static DASH: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(^|\s)--?([A-Za-z])").expect("正規表現"));
    let t = t.replace("（続きは詳細）", "").replace('…', "");
    let t = DASH.replace_all(&t, "$1$2");
    let mut t = t.replace('→', "から").replace('_', " ").replace(['"', '\'', '<', '>', '&', '\\', '✓', '⇄', '⚠', '▶', '×', '「', '」', '・'], " ");
    // 読み違えやすい語を読みに書き換えてから、数と単位の間などの空きを詰める（空きは、読み上げでは不自然な間になる。2 度かけて、重なりも詰める）
    for (a, b) in project_readings(&s.root).iter().map(|(a, b)| (a.as_str(), b.as_str())).chain(READINGS.iter().copied()) {
        t = t.replace(a, b);
    }
    for _ in 0..2 {
        t = GAP.replace_all(&t, "$1$2").into_owned();
    }
    SP.replace_all(&t, " ").trim().trim_start_matches(['、', '。']).trim().to_string()
}

/// 読み上げる長さの上限（字）。長い説明は、聞き切れないうえ、VOICEVOX が 1 回で作れないことがあるので、文の切れ目で切る。
const SAY_MAX: usize = 160;

fn clip(say: String) -> String {
    if say.chars().count() <= SAY_MAX {
        return say;
    }
    let mut out = String::new();
    for s in say.split_inclusive('。') {
        if out.chars().count() + s.chars().count() > SAY_MAX {
            break;
        }
        out.push_str(s);
    }
    if out.is_empty() {
        out = say.chars().take(SAY_MAX).collect();
    }
    format!("{}。続きは画面にあります。", out.trim_end_matches('。'))
}

/// 読み上げの属性（聞かせる文と、その音声）。見せる行に付ける。聞かせる文が空なら空。
pub(super) fn say_data(s: &crate::spec::Spec, say: &str) -> String {
    let say = clip(spoken(s, say));
    if say.chars().count() < 2 {
        return String::new();
    }
    let a = format!("/{}", super::explain::audio_name(FIG_SPEAKER, super::explain::DEFAULT_SPEED, &say));
    format!(" data-say=\"{}\" data-a=\"{a}\"", esc(&say))
}

/// 見せる行と聞かせる文の組（説明の枠の 1 行）。読み上げのとき、この行を強調しながら、聞かせる文を流す。
pub(super) fn line(s: &crate::spec::Spec, display: &str, say: &str) -> String {
    format!("<p{}>{display}</p>", say_data(s, say))
}

/// 見せる文の中の一部に、聞かせる文を付ける（層の説明など）。
pub(super) fn span(s: &crate::spec::Spec, display: &str, say: &str) -> String {
    format!("<span{}>{display}</span>", say_data(s, say))
}

/// 読み上げの音声を、JSON の項目として付ける（`{"a":…,"s":…}`。無ければ空の物）。
pub(super) fn say_json(s: &crate::spec::Spec, say: &str) -> String {
    let say = clip(spoken(s, say));
    if say.chars().count() < 2 {
        return "{}".into();
    }
    let a = format!("/{}", super::explain::audio_name(FIG_SPEAKER, super::explain::DEFAULT_SPEED, &say));
    format!("{{\"a\":{},\"s\":{}}}", js(&a), js(&say))
}

/// ページの図の読み上げに要る音声の一覧（サーバーが求められたときに作り、書き出しが zip に入れる）。
pub fn fig_jobs(html: &str) -> Vec<super::explain::VoiceJob> {
    use std::sync::LazyLock;
    static ATTR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"data-say="([^"]*)" data-a="/(audio/[0-9a-f]{16}\.wav)""#).expect("正規表現"));
    static ESC: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"data-say=\\"([^"\\]*)\\" data-a=\\"/(audio/[0-9a-f]{16}\.wav)\\""#).expect("正規表現"));
    static JSON: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"\{"a":"/(audio/[0-9a-f]{16}\.wav)","s":"([^"]*)"\}"#).expect("正規表現"));
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    let mut add = |audio: String, say: String| {
        if seen.insert(audio.clone()) {
            out.push(super::explain::VoiceJob { audio, speaker: FIG_SPEAKER.into(), speed: super::explain::DEFAULT_SPEED, text: say.clone(), say, mood: String::new() });
        }
    };
    for c in ATTR.captures_iter(html).chain(ESC.captures_iter(html)) {
        add(c[2].to_string(), super::html::unescape(&c[1]));
    }
    for c in JSON.captures_iter(html) {
        add(c[1].to_string(), c[2].to_string());
    }
    out
}

pub(super) const HINT: &str = "図の中の箱や矢印に<b>マウスを載せる</b>と、ここに説明が出ます。<b>押す</b>と説明を止め、もう一度押すと外れます。";

pub(super) fn render(f: Fig) -> String {
    let mut bar = String::new();
    if !f.layers.is_empty() {
        bar.push_str("<span class=\"ibar-l\">表示する範囲：</span><button type=\"button\" class=\"ilay\" data-go=\"0\" aria-pressed=\"true\">すべて</button>");
        for (i, (label, _)) in f.layers.iter().enumerate() {
            bar.push_str(&format!("<button type=\"button\" class=\"ilay\" data-go=\"{}\" aria-pressed=\"false\"><b>{}</b> {}</button>", i + 1, i + 1, esc(label)));
        }
        if f.layers.len() > 1 {
            bar.push_str("<button type=\"button\" class=\"itour\">▶ 順に見せる</button>");
        }
    }
    bar.push_str(&f.bar);
    bar.push_str(&format!("<span class=\"ictl\"><span class=\"icredit\" hidden>音声：{FIG_CREDIT}</span><button type=\"button\" class=\"isnd\" aria-pressed=\"true\" title=\"操作したときに短い音を鳴らす\">♪ 音</button><button type=\"button\" class=\"ispk\" aria-pressed=\"false\" title=\"説明を VOICEVOX の声（{FIG_CREDIT}）で読み上げる\">◉ 読み上げ</button></span>"));
    let whole = if f.layers.is_empty() { String::new() } else { format!("<p class=\"icap\" data-cap=\"0\">{} つの内容を、すべて表示しています（{}）。番号を押すと、その番号までを表示します。</p>", f.layers.len(), f.layers.iter().map(|(l, _)| esc(l)).collect::<Vec<_>>().join("・")) };
    let caps: String = whole + &f.layers.iter().enumerate().map(|(i, (_, c))| format!("<p class=\"icap\" data-cap=\"{}\" hidden>{c}</p>", i + 1)).collect::<String>();
    let tpls: String = f.tpls.iter().map(|(k, h)| format!("<template data-k=\"{}\">{h}</template>", esc(k))).collect();
    format!(
        "<figure class=\"pfig ifig\"{}><div class=\"ibar\">{bar}</div>{caps}<div class=\"istage\"><div class=\"ishow\">{}</div><aside class=\"ipanel\" aria-live=\"polite\">{}</aside></div>{}{tpls}<figcaption>{}</figcaption></figure>",
        f.attrs,
        f.stage,
        if f.hint.is_empty() { HINT.to_string() } else { f.hint },
        f.tail,
        f.caption
    )
}

/// JSON の文字列。
pub(super) fn js(s: &str) -> String {
    super::explain::json_str(s)
}

pub(super) const FIG_CSS: &str = r#"
.ifig{position:relative}
.ibar{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin:0 0 6px}
.ibar-l{font-size:13px;color:var(--mut)}
.ictl{display:flex;flex-wrap:nowrap;align-items:center;gap:6px;margin-left:auto;max-width:100%}
.ibar button,.iop{font:inherit;font-size:13px;line-height:1.4;border:1.5px solid var(--line);background:var(--card);color:var(--fg);border-radius:999px;padding:3px 11px;cursor:pointer;transition:background .2s,border-color .2s,transform .1s}
.ibar button:hover,.iop:hover{border-color:var(--acc)}
.ibar button:active,.iop:active{transform:scale(.96)}
.ibar button[aria-pressed=true]{background:var(--acc);border-color:var(--acc);color:var(--card)}
.ibar .ilay b{display:inline-flex;width:18px;height:18px;border-radius:50%;border:1.5px solid currentColor;align-items:center;justify-content:center;font-size:11px;margin-right:2px}
.ibar .itour,.ibar .iflow-p,.ibar .iseq-p{border-color:#D55E00;color:#B34700;font-weight:700}
.ibar select{font:inherit;font-size:13px;max-width:22em;border:1.5px solid var(--line);border-radius:6px;background:var(--card);color:var(--fg);padding:2px 4px}
.ibar input[type=range]{width:9em;accent-color:#D55E00}
.iflow-ui,.iseq-ui{display:inline-flex;flex-wrap:wrap;gap:6px;align-items:center}
.icap{margin:2px 0 8px;padding:6px 10px;border-radius:6px;background:var(--accbg);font-size:14px;animation:icapin .35s ease}
@keyframes icapin{from{opacity:0;transform:translateY(-4px)}to{opacity:1;transform:none}}
.istage{display:grid;grid-template-columns:minmax(0,1fr) clamp(290px,24vw,460px);gap:12px;align-items:start}
@media (max-width:900px){.istage{grid-template-columns:1fr}}
.ishow{min-width:0}
.ipanel{position:sticky;top:8px;border:1px solid var(--line);border-left:4px solid var(--acc);border-radius:8px;padding:8px 11px;background:var(--bg);font-size:13.5px;line-height:1.6;min-height:96px;overflow-wrap:anywhere}
.ipanel.pflash{animation:ipf .4s ease}
@keyframes ipf{from{background:var(--accbg)}to{background:var(--bg)}}
.ipanel ul{margin:4px 0;padding-left:1.2em}.ipanel p{margin:4px 0}
.ipanel .ist{font-size:12px;color:var(--mut)}.ipanel .ist-s{font-size:18px}
.ipanel .iend{margin-top:6px;color:var(--ok);font-weight:700}
.ipanel .icode{font-family:ui-monospace,monospace;font-size:12.5px;background:var(--code);border-radius:4px;padding:1px 6px;display:inline-block;margin:2px 0}
.ipanel .ichips{display:flex;flex-wrap:wrap;gap:3px;margin:3px 0}.ipanel .ichips span{font-size:12px;border:1px solid var(--line);border-radius:4px;padding:0 5px;background:var(--card)}
.ipanel .ibarx{display:flex;height:12px;border-radius:3px;overflow:hidden;margin:4px 0}.ipanel .ibarx span{display:block;height:100%}
.ipanel .ileg{display:flex;flex-wrap:wrap;gap:4px 10px;font-size:12px}.ipanel .ileg i{display:inline-block;width:10px;height:10px;border-radius:2px;margin-right:3px;vertical-align:-1px}
.ipanel .iops{display:flex;flex-wrap:wrap;gap:6px;margin-top:6px}
.iop.ghost{border-style:dashed;color:var(--mut)}
.ifig [data-l]{transition:opacity .45s ease}
.ifig .lhide{opacity:0!important;visibility:hidden;pointer-events:none}
.ifig .lnew{animation:ilnew .7s ease}
@keyframes ilnew{0%{opacity:0;transform:scale(.94)}60%{opacity:1;transform:scale(1.02)}100%{transform:none}}
.ifig svg *{transform-box:fill-box;transform-origin:center}
.ifig [data-k]{cursor:pointer;transition:opacity .25s,filter .25s}
.ifig [data-k]:focus{outline:none}
.ifig [data-k]:focus-visible{outline:2px solid var(--acc);outline-offset:2px}
.ifig.focus [data-k]:not(.on){opacity:.16}
.ifig [data-k].on{filter:drop-shadow(0 0 3px rgba(213,94,0,.55))}
.ifig line.on,.ifig path.on,.ifig polyline.on{stroke-width:3.5}
.ifig .flowing{stroke-dasharray:7 6!important;animation:idash .7s linear infinite}
@keyframes idash{to{stroke-dashoffset:-13}}
.itok{fill:#D55E00;stroke:var(--card);stroke-width:3;filter:drop-shadow(0 1px 3px rgba(0,0,0,.35));pointer-events:none}
.itrail{fill:none;stroke:#D55E00;stroke-width:6;stroke-linecap:round;stroke-linejoin:round;opacity:.28;pointer-events:none}
.ifig.seqing [data-seq]:not(.done){opacity:.22}
.ifig [data-seq]{transition:opacity .35s,transform .35s,box-shadow .35s}
.ifig [data-seq].cur{transform:translateY(-3px);box-shadow:0 0 0 3px #D55E00}
.ifig .uobj-ar[data-seq].cur{box-shadow:none;color:#D55E00;transform:scale(1.25)}
.ifig [data-st].on rect{stroke:#D55E00;stroke-width:3}
.meter .mbar span{transform-origin:left center}
.meter.ianim .mbar span{transform:scaleX(0)}
.meter.ianim.seen .mbar span{transform:none;transition:transform 1.4s cubic-bezier(.2,.8,.2,1)}
.icredit{font-size:12px;color:var(--mut);white-space:nowrap}.icredit.ifail{white-space:normal}
.say-on{background:var(--hl);border-radius:4px;box-shadow:0 0 0 3px var(--hl);transition:background .2s}
.tipbox{position:absolute;z-index:50;max-width:360px;background:var(--fg);color:var(--bg);font:13.5px/1.6 "Noto Sans JP","Hiragino Sans","Yu Gothic UI",sans-serif;padding:6px 10px;border-radius:6px;box-shadow:0 4px 14px rgba(0,0,0,.25);pointer-events:none}
dfn.t{cursor:help}
.idref{border-bottom:1px dotted currentColor;cursor:help}tspan.idref{text-decoration:underline dotted}
.uhit{fill:transparent;stroke:none;pointer-events:all}
[data-k].on .uhit{fill:var(--accbg)}
.gnav{border:1px solid var(--line);border-radius:10px;background:var(--card);padding:6px 10px;margin:0 0 14px;font-size:13.5px}
.gtop{display:flex;flex-wrap:wrap;gap:6px 14px;align-items:baseline;justify-content:space-between}
.gcrumb a{color:var(--acc)}
.gdocs{display:flex;gap:6px;flex-wrap:wrap;align-items:center}.gdoc{font-weight:700;color:#B34700;border:1.5px solid #D55E00;border-radius:999px;padding:1px 10px;text-decoration:none;white-space:nowrap}.gdoc.on{background:#D55E00;color:#fff}
.jsec h2 .sub{margin-left:10px;font-size:14px;color:var(--mut);font-weight:400}
.jsec{border-top:3px solid var(--line);margin-top:28px;padding-top:6px}.jsec-h{display:flex;flex-wrap:wrap;gap:8px;align-items:center;justify-content:space-between}.sg{display:inline-block;font-size:13px;font-weight:700;border-radius:999px;padding:1px 11px;white-space:nowrap;border:1.5px solid currentColor;background:var(--ex);color:var(--mut)}.sg.valid{background:var(--okbg);color:var(--ok)}.sg.stale{background:var(--warnbg);color:var(--warn)}.jsec.done{opacity:.85}.jsec.done h2{font-size:18px;margin:6px 0 2px}.jdone{color:var(--mut);margin:2px 0 8px}.qpast{margin:6px 0;padding:6px 10px;border-left:3px solid var(--acc);background:var(--ex);font-size:13.5px}.qpast ul{margin:2px 0 0;padding-left:18px}.jplay{font:inherit;font-size:13px;border:1.5px solid var(--acc);color:var(--acc);background:var(--card);border-radius:999px;padding:2px 12px;cursor:pointer}
.gmap{font-weight:700;color:var(--acc);border:1.5px solid var(--acc);border-radius:999px;padding:1px 10px;text-decoration:none;white-space:nowrap}
.gmap.on{background:var(--acc);color:var(--card)}
.gstages{display:flex;flex-wrap:wrap;align-items:center;gap:2px 4px;margin-top:6px}
.gst{padding:1px 8px;border-radius:6px;text-decoration:none;color:var(--fg);border:1px solid transparent}
.gst:hover{border-color:var(--line)}
.gst.on{background:var(--accbg);border-color:var(--acc);font-weight:700}
.gar{color:var(--mut);font-size:12px}
.gkinds{display:flex;flex-wrap:wrap;gap:6px;margin-top:6px}
.gk{display:flex;flex-direction:column;border:1px solid var(--line);border-radius:8px;padding:3px 10px;text-decoration:none;color:var(--fg);line-height:1.35;min-width:7em}
.gk span{font-size:11.5px;color:var(--mut)}
.gk:hover{border-color:var(--acc)}
.gk.on{border:2px solid var(--acc);background:var(--accbg)}
.mkinds{display:flex;flex-wrap:wrap;align-items:stretch;gap:6px;margin:8px 0 14px}
.mkind{flex:1 1 150px;border:1.5px solid var(--acc);border-radius:10px;padding:8px 10px;background:var(--card);font-size:13.5px}
.mkind p{margin:4px 0}.mkn b{display:inline-flex;width:20px;height:20px;border-radius:50%;background:var(--acc);color:var(--card);align-items:center;justify-content:center;font-size:12px;margin-right:4px}
.mkw{font-size:12px;color:var(--mut)}
.mkind.jdoc{border-color:#D55E00}.mkind.jdoc .mkn b{background:#D55E00;width:auto;padding:0 6px;border-radius:9px}
.mkar{align-self:center;color:var(--mut);font-weight:700}
.mtasks{list-style:none;padding:0;margin:8px 0}
.mtasks li{display:flex;flex-wrap:wrap;gap:4px 12px;align-items:baseline;justify-content:space-between;border-bottom:1px dashed var(--line);padding:7px 2px}
.mtasks a{font-weight:700;white-space:nowrap}
.mstages td,.mstages th{vertical-align:top}.mparts{font-size:13px}
.iplay{font:inherit;font-size:12px;border:1.5px solid #D55E00;color:#B34700;background:var(--card);border-radius:999px;padding:0 8px;cursor:pointer}
.ilink{display:block}
.ilink-f{position:sticky;top:0;z-index:3;background:var(--bg);padding:6px 0 4px;border-bottom:1px solid var(--line);box-shadow:0 6px 8px -8px rgba(0,0,0,.25)}
.ilink-f .ifig{margin:0}
.ilink-f .istage{grid-template-columns:1fr}
.ilink-f .ipanel{display:none}
.ilink-f .icap{display:none}
.ilink-f .ishow svg{max-height:28vh;width:auto;max-width:100%;display:block;margin:0 auto}
.ilink-f figcaption{display:none}
@media (max-width:1499px){.ilink-t [id]{scroll-margin-top:calc(28vh + 130px)}}
@media (min-width:1500px){.ilink{display:grid;grid-template-columns:minmax(0,5fr) minmax(0,6fr);gap:20px;align-items:start}.ilink-f{top:8px;border:1px solid var(--line);border-radius:10px;padding:8px;box-shadow:none}.ilink-f .ishow svg{max-height:82vh}.ilink-t{min-width:0}.ilink-t>:first-child{margin-top:0}}
.ilink-note{font-size:13px;color:var(--mut);margin:6px 0 0}
.ilink.focus .ilink-t tr[data-k]:not(.on){opacity:.3}
.ilink-t tr[data-k]{cursor:pointer;transition:opacity .25s,background .25s}
.ilink-t tr[data-k].on{background:var(--warnbg)}
.ugray{fill:var(--card);stroke:var(--mut)}
.why{border:1px solid var(--line);border-left:5px solid var(--ok);border-radius:8px;background:var(--okbg);padding:8px 12px;margin:10px 0 14px}
.whyh{font-size:12.5px;color:var(--mut);font-weight:700}
.why p{margin:4px 0}.why summary{cursor:pointer;color:var(--acc);font-size:14px}
.whyb{white-space:pre-wrap;font-size:14.5px;margin:6px 0}
.whymiss{color:var(--warn);background:var(--warnbg);border-radius:4px;padding:2px 6px}
.fpl{list-style:none;padding:0;margin:8px 0}.fpl li{border-bottom:1px dashed var(--line);padding:6px 0}.fpl .fpt{font-weight:700}.fpl .fpp{font-size:14px}
@media (prefers-reduced-motion:reduce){.ifig *,.ipanel,.icap{animation:none!important;transition:none!important}}
"#;

pub(super) const FIG_JS: &str = r#"
(function(){
if(window.__sdhFig)return;window.__sdhFig=1;
const RM=!!(window.matchMedia&&matchMedia('(prefers-reduced-motion: reduce)').matches);
const gb=(k,d)=>{try{const v=localStorage.getItem(k);return v===null?d:v==='1';}catch(e){return d;}};
const sb=(k,v)=>{try{localStorage.setItem(k,v?'1':'0');}catch(e){}};
let SND=gb('sdh-snd',true),SPK=gb('sdh-spk',false),AC=null,AU=null;
function tone(f,d,type,vol,dl){if(!SND)return;try{AC=AC||new(window.AudioContext||window.webkitAudioContext)();if(AC.state==='suspended')AC.resume();const t=AC.currentTime+(dl||0),o=AC.createOscillator(),g=AC.createGain();o.type=type||'sine';o.frequency.setValueAtTime(f,t);g.gain.setValueAtTime(0.0001,t);g.gain.exponentialRampToValueAtTime(vol||0.08,t+0.02);g.gain.exponentialRampToValueAtTime(0.0001,t+d);o.connect(g);g.connect(AC.destination);o.start(t);o.stop(t+d+0.05);}catch(e){}}
const S={tick:()=>tone(1046,0.07,'sine',0.04),layer:k=>tone(392*Math.pow(2,k/5),0.2,'triangle',0.07),hop:k=>tone(523*Math.pow(2,(k%12)/7),0.22,'sine',0.08),warn:()=>{tone(196,0.32,'triangle',0.1);tone(185,0.32,'triangle',0.07,0.06);},end:()=>{tone(659,0.3,'sine',0.07);tone(784,0.3,'sine',0.07,0.12);tone(1047,0.5,'sine',0.07,0.24);}};
// 読み上げは、sdh が VOICEVOX で作った音声（data-a）を鳴らす。作れなかったときは、その旨を図の上に出す
let GEN=0;
function hush(){GEN++;if(AU){try{AU.pause();}catch(e){}AU=null;}document.querySelectorAll('.say-on').forEach(e=>e.classList.remove('say-on'));}
// 枠の中の聞かせる文（data-a）を順に流し、流している行を強調する
async function speakIn(box){if(!SPK||!box)return;hush();const g=GEN;const els=[...box.querySelectorAll('[data-a]')];for(const e of els){if(g!==GEN)return;e.classList.add('say-on');await speak1(e.dataset.a,g);e.classList.remove('say-on');}}
function fail(){document.querySelectorAll('.icredit').forEach(c=>{c.hidden=false;c.classList.add('ifail');c.textContent='この資料には、図の読み上げの音声が入っていません。説明は、箱に触れると文字で読めます';});}
function speak(a){if(!SPK||!a)return Promise.resolve();hush();return speak1(a,GEN);}
function speak1(a,g){if(!SPK||!a||g!==GEN)return Promise.resolve();return new Promise(r=>{let done=false;const fin=()=>{if(!done){done=true;r();}};try{const au=new Audio(a);AU=au;au.onended=fin;au.onerror=()=>{fail();fin();};au.play().catch(()=>{fail();fin();});setTimeout(fin,60000);}catch(e){fin();}});}
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const txt=el=>el?(el.innerText||el.textContent||'').replace(/\s+/g,' ').trim():'';
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function ease(t){return t<.5?2*t*t:1-Math.pow(-2*t+2,2)/2;}
function anim(ms,fn){return new Promise(r=>{if(RM||ms<=0){fn(1);r();return;}const t0=performance.now();const st=now=>{const p=Math.min(1,(now-t0)/ms);fn(ease(p));if(p<1)requestAnimationFrame(st);else r();};requestAnimationFrame(st);});}
const NS='http://www.w3.org/2000/svg';
function mk(tag,a,parent){const e=document.createElementNS(NS,tag);for(const k in a)e.setAttribute(k,a[k]);if(parent)parent.appendChild(e);return e;}
function syncToggles(){document.querySelectorAll('.isnd').forEach(b=>b.setAttribute('aria-pressed',SND));document.querySelectorAll('.ispk').forEach(b=>b.setAttribute('aria-pressed',SPK));document.querySelectorAll('.icredit').forEach(c=>{c.hidden=!SPK;});}
document.addEventListener('click',e=>{
 const b=e.target.closest&&e.target.closest('.isnd,.ispk,[data-play-flow]');if(!b)return;
 if(b.classList.contains('isnd')){SND=!SND;sb('sdh-snd',SND);syncToggles();S.tick();}
 else if(b.classList.contains('ispk')){SPK=!SPK;sb('sdh-spk',SPK);syncToggles();if(!SPK)hush();S.tick();}
 else{const F=document.querySelector('.ifig[data-flow-layer]');if(F&&F._playFlow){e.preventDefault();F.scrollIntoView({behavior:RM?'auto':'smooth',block:'start'});F._playFlow(b.dataset.playFlow);}}
});
function init(F){
 const R=F.closest('.ilink')||F;
 const panel=F.querySelector('.ipanel');const hint=panel?panel.innerHTML:'';
 const tpl={};F.querySelectorAll('template[data-k]').forEach(t=>{tpl[t.dataset.k]=t.innerHTML;});
 const capEl=k=>F.querySelector('[data-cap="'+k+'"]');
 const keys=el=>(el.getAttribute('data-k')||'').split(' ').filter(Boolean);
 const items=[...R.querySelectorAll('[data-k]')].filter(e=>e.tagName!=='TEMPLATE'&&(e.closest('.ifig')===F||!e.closest('.ifig')));
 const btns=[...F.querySelectorAll('[data-go]')];const n=Math.max(0,btns.length-1); // 「すべて」（0）を除いた層の数
 let pin=null,busy=null;
 const show=html=>{if(!panel)return;panel.innerHTML=html;panel.classList.remove('pflash');void panel.offsetWidth;panel.classList.add('pflash');};
 function focusOn(el){const ks=keys(el),p=ks[0];F.classList.add('focus');R.classList.add('focus');items.forEach(e=>{const ek=keys(e);e.classList.toggle('on',ek.includes(p)||ks.includes(ek[0]));});if(tpl[p]!==undefined)show(tpl[p]);}
 function unfocus(){F.classList.remove('focus');R.classList.remove('focus');items.forEach(e=>e.classList.remove('on'));if(panel&&!pin&&!busy)panel.innerHTML=hint;}
 function setStep(k,quiet){
  F.querySelectorAll('[data-l]').forEach(e=>{const l=+e.getAttribute('data-l');const vis=k===0||(e.hasAttribute('data-only')?l===k:l<=k);e.classList.toggle('lhide',!vis);if(vis&&l===k&&!quiet&&!RM){e.classList.remove('lnew');void e.getBoundingClientRect();e.classList.add('lnew');}});
  btns.forEach(b=>b.setAttribute('aria-pressed',String(+b.dataset.go===k)));
  F.querySelectorAll('[data-cap]').forEach(c=>{c.hidden=+c.dataset.cap!==k;});
  if(!quiet)S.layer(k||n);
  if(F._onStep)F._onStep(k);
  pin=null;F.classList.remove('pinned');unfocus();}
 items.forEach(e=>{if(!e.hasAttribute('tabindex'))e.setAttribute('tabindex','0');
  if(e.tagName!=='A'&&!e.hasAttribute('role'))e.setAttribute('role','button');
  const on=()=>{if(!pin&&!busy)focusOn(e);};const off=()=>{if(!pin&&!busy)unfocus();};
  e.addEventListener('pointerenter',on);e.addEventListener('pointerleave',off);e.addEventListener('focus',on);e.addEventListener('blur',off);
  const act=ev=>{if(e.tagName==='A')return;ev.stopPropagation();if(busy)return;if(pin===e){pin=null;F.classList.remove('pinned');unfocus();S.tick();return;}pin=null;focusOn(e);pin=e;F.classList.add('pinned');(e.hasAttribute('data-warn')?S.warn:S.tick)();speakIn(panel);
   if(R!==F&&F.contains(e)){const row=R.querySelector('.ilink-t .on');if(row)row.scrollIntoView({block:'center',behavior:RM?'auto':'smooth'});}
   if(R!==F&&!F.contains(e)){F.scrollIntoView({block:'nearest'});}};
  e.addEventListener('click',act);e.addEventListener('keydown',ev=>{if(ev.key==='Enter'||ev.key===' '){ev.preventDefault();act(ev);}});});
 F.addEventListener('click',ev=>{if(pin&&!ev.target.closest('.ipanel,.ibar,[data-k]')){pin=null;F.classList.remove('pinned');unfocus();}});
 const tb=F.querySelector('.itour');let tour=null;
 function stopAll(){hush();if(tour){tour.stop=true;tour=null;}if(tb)tb.textContent='▶ 順に見せる';if(F._stopPlay)F._stopPlay();}
 btns.forEach(b=>b.addEventListener('click',()=>{stopAll();setStep(+b.dataset.go);speakIn(capEl(b.dataset.go));}));
 if(tb)tb.addEventListener('click',async()=>{if(tour){stopAll();return;}stopAll();const me=tour={stop:false};tb.textContent='■ 停止する';
  for(let k=1;k<=n;k++){if(me.stop)return;setStep(k);await Promise.all([speakIn(capEl(k)),wait(RM?900:3400)]);}
  if(!me.stop){setStep(0,true);S.end();tour=null;tb.textContent='▶ 順に見せる';}});
 const seqEls=[...F.querySelectorAll('[data-seq]')];
 if(seqEls.length){const m=Math.max(...seqEls.map(e=>+e.dataset.seq))+1;const r=F.querySelector('.iseq-r'),pb=F.querySelector('.iseq-p');let run=null;
  const at=i=>{F.classList.add('seqing');seqEls.forEach(e=>{const s=+e.dataset.seq;e.classList.toggle('done',s<=i);e.classList.toggle('cur',s===i);});if(r)r.value=i;const t=tpl['seq:'+i];if(t!==undefined)show(t);};
  const stopSeq=()=>{if(run){run.stop=true;run=null;}busy=null;if(pb)pb.textContent=pb.dataset.label;};
  if(r){r.max=m-1;r.addEventListener('input',()=>{stopSeq();at(+r.value);S.hop(+r.value);busy={};});}
  if(pb){pb.dataset.label=pb.textContent;pb.addEventListener('click',async()=>{if(run){stopSeq();return;}const me=run={stop:false};busy=me;pb.textContent='■ 停止する';
   for(let i=0;i<m;i++){if(me.stop)return;at(i);S.hop(i);await Promise.all([speakIn(panel),wait(RM?600:1600)]);}
   if(!me.stop){S.end();run=null;busy=null;pb.textContent='▶ もう一度';}});}
 }
 const fj=F.querySelector('script.iflows');if(fj){try{flows(F,JSON.parse(fj.textContent),{show,items,keys,panel,setBusy:b=>{busy=b;}});}catch(e){}}
 const sj=F.querySelector('script.istate');if(sj){try{states(F,JSON.parse(sj.textContent),{show,panel});}catch(e){}}
 syncToggles();
 // 初めは全部を見せる（1 つ目の層だけだと、図の大半が空いて見えるため）
 if(n)setStep(0,true);
 // 外から指す（#k=キー）：その要素が見える層へ切り替えて、説明を止めて出す
 F._pick=el=>{if(n){const b=F.querySelector('[data-go="0"]');if(b)b.click();}
  setTimeout(()=>{pin=null;focusOn(el);pin=el;F.classList.add('pinned');F.scrollIntoView({block:'start',behavior:RM?'auto':'smooth'});},RM?0:350);};
}
function flows(F,D,h){
 const svg=F.querySelector('.ishow svg');const sel=F.querySelector('.iflow-sel'),pb=F.querySelector('.iflow-p'),r=F.querySelector('.iflow-r');
 let tok=null,trail=null,run=null,cur=null;
 const fl=id=>D.flows.find(f=>f.id===id)||D.flows[0];
 const P=c=>D.pos[c]||[0,0];
 function ensure(){if(!tok){trail=mk('polyline',{class:'itrail',points:''},svg);tok=mk('circle',{class:'itok',r:11},svg);}}
 function clear(){if(tok){tok.remove();trail.remove();tok=trail=null;}F.querySelectorAll('.flowing').forEach(e=>e.classList.remove('flowing'));F.classList.remove('focus');h.items.forEach(e=>e.classList.remove('on'));}
 function mark(f,i){const s=f.steps[i];F.classList.add('focus');const ks=['ctx:'+s.c];if(i>0&&s.v)ks.push('rel:'+s.v);
  h.items.forEach(e=>{e.classList.toggle('on',ks.includes(h.keys(e)[0]));});
  F.querySelectorAll('.flowing').forEach(e=>e.classList.remove('flowing'));
  if(i>0&&s.v)h.items.forEach(e=>{if(h.keys(e)[0]==='rel:'+s.v&&e.tagName==='line')e.classList.add('flowing');});
  h.show('<div class="ist">'+esc(f.id)+'　手順 '+(i+1)+' / '+f.steps.length+'</div>'+s.h);if(r)r.value=i;}
 function place(f,i){ensure();const p=P(f.steps[i].c);tok.setAttribute('cx',p[0]);tok.setAttribute('cy',p[1]);trail.setAttribute('points',f.steps.slice(0,i+1).map(s=>P(s.c).join(',')).join(' '));mark(f,i);}
 async function hop(f,i){ensure();const a=P(f.steps[i-1].c),b=P(f.steps[i].c);const pts=f.steps.slice(0,i).map(s=>P(s.c).join(',')).join(' ');
  await anim(950,t=>{const x=a[0]+(b[0]-a[0])*t,y=a[1]+(b[1]-a[1])*t;tok.setAttribute('cx',x);tok.setAttribute('cy',y);trail.setAttribute('points',pts+' '+x+','+y);});place(f,i);}
 const stop=()=>{hush();if(run){run.stop=true;run=null;}h.setBusy(null);if(pb)pb.textContent='▶ 再生';};
 F._stopPlay=stop;
 async function play(id){stop();const f=fl(id);if(sel)sel.value=f.id;cur=f;const me=run={stop:false};h.setBusy(me);if(pb)pb.textContent='■ 停止する';if(r)r.max=f.steps.length-1;
  place(f,0);S.hop(0);await Promise.all([speakIn(h.panel),wait(RM?500:1300)]);
  for(let i=1;i<f.steps.length;i++){if(me.stop)return;await hop(f,i);if(me.stop)return;if(f.steps[i].w)S.warn();else S.hop(i);await Promise.all([speakIn(h.panel),wait(RM?500:1300)]);}
  if(!me.stop){S.end();h.show(h.panel.innerHTML+'<div class="iend">✓ '+esc(f.e)+'</div>');speak(f.end.a);run=null;h.setBusy({});if(pb)pb.textContent='▶ もう一度';}}
 if(pb)pb.addEventListener('click',()=>{if(run){stop();return;}play(sel?sel.value:D.flows[0].id);});
 if(sel)sel.addEventListener('change',()=>{stop();const f=fl(sel.value);cur=f;if(r){r.max=f.steps.length-1;}place(f,0);h.setBusy({});S.tick();});
 if(r)r.addEventListener('input',()=>{stop();const f=cur||fl(sel?sel.value:'');cur=f;r.max=f.steps.length-1;const i=Math.min(+r.value,f.steps.length-1);place(f,i);S.hop(i);h.setBusy({});});
 F._playFlow=id=>{const lay=F.dataset.flowLayer;const btn=F.querySelector('[data-go="'+lay+'"]');if(btn&&btn.getAttribute('aria-pressed')!=='true')btn.click();setTimeout(()=>play(id),RM?0:500);};
 F._onStep=k=>{if(k!==+F.dataset.flowLayer){stop();clear();}if(k===0||k===+F.dataset.flowLayer){const f=fl(sel?sel.value:'');cur=f;if(r)r.max=f.steps.length-1;}};
}
function states(F,D,h){
 const svg=F.querySelector('.ishow svg');let cur=D.start,tok=null;
 function place(){if(!tok)tok=mk('circle',{class:'itok',r:9},svg);const p=D.pos[cur];tok.setAttribute('cx',p[0]);tok.setAttribute('cy',p[1]);}
 function render(){const ops=D.moves.filter(m=>m[0]===cur);const term=D.term.includes(cur);
  let html='<div class="ist">今の状態</div><b class="ist-s">'+esc(cur)+'</b>';
  if(term)html+='<p>終端の状態です。ここから先へは移りません。</p>';
  html+=ops.length?'<p>この状態で実行できる操作です。押すと、マーカーが次の状態へ移ります。</p>':(term?'':'<p class="dim">この状態からできる操作はありません。</p>');
  html+='<div class="iops"></div>';h.show(html);const box=h.panel.querySelector('.iops');
  ops.forEach(m=>{const b=document.createElement('button');b.type='button';b.className='iop';b.textContent=m[2]+' → '+m[1];b.onclick=()=>go(m);box.appendChild(b);});
  const rb=document.createElement('button');rb.type='button';rb.className='iop ghost';rb.textContent='最初の状態へ戻す';rb.onclick=()=>{cur=D.start;place();S.tick();render();};box.appendChild(rb);
  F.querySelectorAll('[data-st]').forEach(e=>e.classList.toggle('on',e.dataset.st===cur));}
 async function go(m){const a=D.pos[m[0]],b=D.pos[m[1]];F.querySelectorAll('[data-mv]').forEach(e=>e.classList.toggle('flowing',e.dataset.mv===String(m[3])));
  await anim(750,t=>{const x=a[0]+(b[0]-a[0])*t,y=a[1]+(b[1]-a[1])*t-Math.sin(Math.PI*t)*36;tok.setAttribute('cx',x);tok.setAttribute('cy',y);});
  cur=m[1];place();if(D.term.includes(cur))S.end();else S.hop(D.states.indexOf(cur));render();speak(m[4]&&m[4].a);}
 place();render();
}
function count(){const els=[...document.querySelectorAll('[data-count]')];const ms=[...document.querySelectorAll('.meter.ianim')];
 const go=el=>{const to=+el.dataset.count;anim(1400,t=>{el.textContent=Math.round(to*t);});};
 if(!('IntersectionObserver' in window)){els.forEach(go);ms.forEach(m=>m.classList.add('seen'));return;}
 const io=new IntersectionObserver(es=>{es.forEach(en=>{if(!en.isIntersecting)return;io.unobserve(en.target);if(en.target.dataset.count!==undefined)go(en.target);else en.target.classList.add('seen');});},{threshold:.4});
 els.forEach(e=>io.observe(e));ms.forEach(e=>io.observe(e));}
// ツールチップ：ブラウザーの title は出るまでに間があり、文字の形もページと違うので、自前ですぐに出す
(function(){const tip=document.createElement('div');tip.className='tipbox';tip.setAttribute('role','tooltip');tip.hidden=true;document.body.appendChild(tip);
 document.querySelectorAll('[title]').forEach(e=>{if(e.closest('svg'))return;e.dataset.tip=e.getAttribute('title');e.removeAttribute('title');if(e.tagName==='DFN'&&!e.hasAttribute('tabindex'))e.setAttribute('tabindex','0');});
 let cur=null;
 const place=e=>{const r=e.getBoundingClientRect();tip.hidden=false;const w=tip.offsetWidth,h=tip.offsetHeight;let x=r.left+r.width/2-w/2;x=Math.max(8,Math.min(x,innerWidth-w-8));let y=r.bottom+6;if(y+h>innerHeight-8)y=r.top-h-6;tip.style.left=(x+scrollX)+'px';tip.style.top=(y+scrollY)+'px';};
 const show=e=>{cur=e;tip.textContent=e.dataset.tip;place(e);};const hide=()=>{cur=null;tip.hidden=true;};
 document.addEventListener('pointerover',ev=>{const e=ev.target.closest&&ev.target.closest('[data-tip]');if(e&&e!==cur)show(e);else if(!e&&cur)hide();});
 document.addEventListener('focusin',ev=>{const e=ev.target.closest&&ev.target.closest('[data-tip]');if(e)show(e);});
 document.addEventListener('focusout',hide);window.addEventListener('scroll',()=>{if(cur)place(cur);},{passive:true});
 document.addEventListener('keydown',ev=>{if(ev.key==='Escape')hide();});})();
document.querySelectorAll('.ifig').forEach(init);count();
(function(){const h=decodeURIComponent(location.hash||'');if(!h.startsWith('#k='))return;const key=h.slice(3);
 if(key.startsWith('flow:')){const F=document.querySelector('.ifig[data-flow-layer]');if(F&&F._playFlow)F._playFlow(key.slice(5));return;}
 for(const F of document.querySelectorAll('.ifig')){const el=[...F.querySelectorAll('[data-k]')].find(e=>e.tagName!=='TEMPLATE'&&(e.getAttribute('data-k')||'').split(' ')[0]===key);if(el&&F._pick){F._pick(el);return;}}})();
})();
"#;
