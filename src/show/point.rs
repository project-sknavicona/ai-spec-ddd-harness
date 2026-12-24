//! 要判断事項の一覧の「要点」。ページを開いて最初の画面で、結論・どこを見るか・全体の形が分かるようにする。
//!
//! 根拠にした手法：
//!   - 結論を先に（BLUF・逆ピラミッド、公用文作成の考え方「結論は最初の段落で」）
//!   - 文と図を組み合わせる・要の所を目立たせる・文を図の近くに置く（Mayer の multimedia・signaling・spatial contiguity）
//!   - 主な言葉を先に示す（pre-training）。例えは、似ている所と当てはまらない所を必ず並べる（Teaching With Analogies）
//!   - 色だけに頼らない（記号と文字を添える）。色は色覚の多様性に配慮した Okabe-Ito の組から選ぶ
//!
//! 図は仕様（YAML）から機械的に作る。プロジェクトごとの知識は持たない。

use std::collections::BTreeMap;

use super::html::{esc, fit};
use super::{Question, View};
use crate::spec::Spec;

/// コンテキストの色（Okabe-Ito から、黒と黄を除いた 6 色。コンテキストの並び順に割り当て、全部の図で同じ色を使う）。
const CTX_COLORS: [&str; 6] = ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#56B4E9", "#D55E00"];

pub(super) fn ctx_color(s: &Spec, name: &str) -> &'static str {
    let i = s.context_map.as_ref().and_then(|d| d.value.contexts.iter().position(|c| c.name == name)).unwrap_or(0);
    CTX_COLORS[i % CTX_COLORS.len()]
}

fn ctx_title(s: &Spec, name: &str) -> String {
    s.context_map.as_ref().and_then(|d| d.value.contexts.iter().find(|c| c.name == name)).map(|c| if c.title.is_empty() { c.name.clone() } else { c.title.clone() }).unwrap_or_else(|| name.to_string())
}

/// 決めることの分類（ラベル）。読む人が、どれから見るかを決められるように。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Cat {
    /// 規則が、直しが要りそうな所を見つけた
    Watch,
    /// 多くの要素を、共通の理由でまとめて引き受ける
    Bulk,
    /// 中身を確かめて、よいかを決める
    Check,
}

pub(super) fn cat(q: &Question) -> Cat {
    match q.rule {
        "M4" | "R6" => Cat::Bulk,
        "S4" if q.title.contains("まとめて") => Cat::Bulk,
        "F8" | "F9" | "S9" | "R10" | "S8" | "R9" | "R1" | "R3" | "R7" | "R8" | "M5" | "F7" | "S5" | "V2" | "V5" | "V6" | "V7" | "V8" | "V10" | "M1" | "R2" | "R5" => Cat::Watch,
        _ => Cat::Check,
    }
}

pub(super) fn cat_badge(c: Cat) -> &'static str {
    match c {
        Cat::Watch => "<span class=\"cat watch\">⚠ 気になる所</span>",
        Cat::Bulk => "<span class=\"cat bulk\">▤ まとめて引き受ける</span>",
        Cat::Check => "<span class=\"cat check\">？ 確認する</span>",
    }
}

/// 問いの最初の文（「。」まで、句点は除く）。早見表の 1 行にする。
fn short_title(t: &str) -> String {
    let t = t.replace('`', "");
    let first = t.split('。').next().unwrap_or(&t).to_string();
    first
}

/// 要点の節（HTML）。h2 は呼び出し側が付ける。
pub(super) fn point(s: &Spec, v: &View, how: &str, kind: &str, blocked: &[String]) -> String {
    let mut o = String::new();
    // 1. 結論の 1〜2 文
    let qs = &v.questions;
    let nums = |c: Cat| -> Vec<usize> { qs.iter().enumerate().filter(|(_, q)| cat(q) == c).map(|(i, _)| i + 1).collect() };
    let (w, b, c) = (nums(Cat::Watch), nums(Cat::Bulk), nums(Cat::Check));
    let list = |v: &[usize]| v.iter().map(|n| format!("<a href=\"#q-{n}\">{n}</a>")).collect::<Vec<_>>().join("・");
    let mut parts = vec![];
    if !w.is_empty() {
        parts.push(format!("<span class=\"cat watch\">⚠ 気になる所</span> {} 件（決めること {}）", w.len(), list(&w)));
    }
    if !b.is_empty() {
        parts.push(format!("<span class=\"cat bulk\">▤ まとめて引き受ける</span> {} 件（{}）", b.len(), list(&b)));
    }
    if !c.is_empty() {
        parts.push(format!("<span class=\"cat check\">？ 確認する</span> {} 件（{}）", c.len(), list(&c)));
    }
    let head = if qs.is_empty() { format!("この{how}で決めることはありません。") } else { format!("この{how}で決めることは <b>{} 件</b>です。", qs.len()) };
    o.push_str(&format!("<div class=\"bluf\"><p class=\"bluf-main\">{head}</p>"));
    if !parts.is_empty() {
        o.push_str(&format!("<p class=\"bluf-cats\">{}</p>", parts.join("　")));
    }
    if !w.is_empty() {
        o.push_str("<p class=\"bluf-sub\">⚠ の項目は、規則が「直しが要りそう」な所を見つけたものです。先に読みます。</p>");
    }
    let cmd = if how == "審査" { "examine" } else { "approve" };
    o.push_str(&format!("<p class=\"bluf-rec\">決めたら：よければ端末で <code>sdh {cmd} {}</code> を打って記録（AI のセッションの中では打てません）。直してほしいときは、決めることの番号を添えて書いた人へ。</p>", esc(&v.bundle)));
    if !blocked.is_empty() {
        o.push_str(&format!("<p class=\"bluf-block\">【待ち】今はまだ記録できません。先に {} が有効になる必要があります。要判断事項の一覧は今から読めます。</p>", blocked.join("、")));
    }
    o.push_str("</div>");
    // 要判断事項の一覧には、決めることだけを書く（コンテキスト・機能などの設計の中身は、概要に書く）。工程の状態は、要判断事項の一覧の先頭にまとめて出す
    let _ = (s, kind);
    // 4. 決めることの早見表
    if !qs.is_empty() {
        // ⚠ を先に、まとめて引き受けるもの、確かめるものの順に並べる（番号は変えない）
        let rank = |q: &Question| match cat(q) {
            Cat::Watch => 0,
            Cat::Bulk => 1,
            Cat::Check => 2,
        };
        let mut order: Vec<(usize, &Question)> = qs.iter().enumerate().collect();
        order.sort_by_key(|(i, q)| (rank(q), *i));
        let rows: String = order
            .into_iter()
            .map(|(i, q)| format!("<li><a href=\"#q-{}\"><b class=\"qn\">{}</b>{}<span class=\"qt\">{}</span></a></li>", i + 1, i + 1, cat_badge(cat(q)), esc(&short_title(&q.title))))
            .collect();
        o.push_str(&format!("<div class=\"glance\"><div class=\"glance-h\">決めることの早見表（押すと、その項目へ）</div><ol class=\"glance-l\">{rows}</ol></div>"));
    }
    o
}

/// 概要の先頭：主役の図（決めることの印は付けない）と、主な言葉の例え。
pub(super) fn design_head(s: &Spec, v: &View, kind: &str) -> String {
    let fig = match kind {
        // 検査範囲：このシステムと、外のもの（検査対象外）の境目を、システム関連図で先に見せる
        "field" => format!("{}{}", system_context(s), field_fig(s, &[])),
        // 戦略設計：コンテキストと関係の図、流れの帯、値がコンテキストを渡るときの姿（オブジェクト図。例として、通るコンテキストがいちばん多い流れ）
        "strategy" => {
            let example = s.flows.iter().filter(|d| object_diagram(s, &d.value).len() > 0).max_by_key(|d| d.value.steps.len()).map(|d| object_diagram(s, &d.value)).unwrap_or_default();
            format!("{}{example}", strategy_fig(s, &[]))
        }
        // 戦術設計：コンテキストごとの集約と決まりの数（元からある図）と、ドメインモデル図
        "model" => format!("{}{}", model_fig(s, v, &[]), domain_model(s, v)),
        // 機能仕様：ユースケース図と、機能 × コンテキストの濃淡図
        "feature" => format!("{}{}", use_case(s), feature_fig(s, v, &[])),
        "verify" => format!("{}{}", verify_fig(s, v, &[]), quality_fig(s, v)),
        _ => String::new(),
    };
    format!("{fig}{}", analogies(kind))
}


fn figure(svg_or_html: &str, caption: &str) -> String {
    format!("<figure class=\"pfig\">{svg_or_html}<figcaption>{caption}</figcaption></figure>")
}

// ---------------------------------------------------------------- 検査範囲

fn field_fig(s: &Spec, qs: &[Question]) -> String {
    let Some(d) = &s.field else { return String::new() };
    let f = &d.value;
    let code = f.code.clone().unwrap_or_default();
    // 要判断事項の一覧では、検査するフォルダーの全体図は出さない（概要で見る）。決めることに関わる例外と検査対象外だけを出す
    let mut html = if qs.is_empty() { figure(&super::html::scope_svg(f, &code), "緑の枠の中が、sdh コマンドが検査するフォルダーです。枠の中の箱が、コンテキストと、その中の層です。枠の外は検査しません（検査対象外）。") } else { String::new() };
    // 置き場所の対応のうち、多数の形（先頭のフォルダーがいちばん多いもの）と違う「例外」を、矢印で見せる
    let mut heads: BTreeMap<&str, usize> = BTreeMap::new();
    for m in &code.contexts {
        *heads.entry(m.r#match.split('/').next().unwrap_or("")).or_default() += 1;
    }
    let main = heads.iter().max_by_key(|(_, n)| **n).map(|(h, _)| *h).unwrap_or("");
    let ex: Vec<_> = code.contexts.iter().filter(|m| m.r#match.split('/').next().unwrap_or("") != main).collect();
    if !ex.is_empty() {
        let rows: String = ex
            .iter()
            .map(|m| {
                let n = qs.iter().position(|q| q.title.contains(&m.r#match)).map(|i| format!("<a class=\"qb check\" href=\"#q-{}\">決めること {}</a>", i + 1, i + 1)).unwrap_or_default();
                format!(
                    "<li><code>{}</code><span class=\"fa\">→</span><span class=\"chip\" style=\"--c:{}\">{}</span><span class=\"dim\">の {} 層</span>{n}</li>",
                    esc(&m.r#match),
                    ctx_color(s, &m.context),
                    esc(&ctx_title(s, &m.context)),
                    esc(&layer_word(&m.layer))
                )
            })
            .collect();
        html.push_str(&format!(
            "<div class=\"flows\"><div class=\"glance-h\">ふつうの保存場所（<code>{main}/{{コンテキスト}}/{{層}}/**</code>）と違う、例外の割り当て {} 件</div><ul class=\"exl\">{rows}</ul></div>",
            ex.len()
        ));
    }
    // 検査対象外（検査しないもの）をラベルで並べる。長すぎて別の決まりが混ざっていそうなものには印を付ける
    if !f.out_of_field.is_empty() && !qs.is_empty() {
        let items: String = f
            .out_of_field
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let long = qs.iter().position(|q| q.rule == "F7" && q.title.contains(&format!("{} 件目", i + 1)));
                let mark = long.map(|n| format!(" <a class=\"cat watch\" href=\"#q-{}\">⚠ 決めること {}：{} 字。別のルールが混ざっていそう</a>", n + 1, n + 1, o.item.chars().count())).unwrap_or_default();
                format!("<li><b>{}</b>　{}{mark}</li>", i + 1, esc(&super::head_of(&super::first_sentence(&o.item), 48)))
            })
            .collect();
        html.push_str(&format!("<div class=\"flows\"><div class=\"glance-h\">検査しないもの（検査対象外）{} 件</div><ol class=\"oof\">{items}</ol></div>", f.out_of_field.len()));
    }
    html
}

fn layer_word(l: &str) -> String {
    match l {
        "presentation" => "表示・エントリーポイント".into(),
        "domain" => "業務の規則".into(),
        "application" => "手順".into(),
        "infrastructure" => "外とのやり取り".into(),
        _ => l.to_string(),
    }
}

// ---------------------------------------------------------------- 仕様の全体像（index）

/// index の「このシステムでできること」：コンテキストと関係の図と、機能を「いちばん多く関わるコンテキスト」の色で分けた一覧。
pub fn system_overview(s: &Spec) -> String {
    // 仕様の全体像：システム関連図（何と何がつながるか）と、ユースケース図（利用者が何をするか）
    // 元からある図（コンテキストと関係の図、コンテキストの色で分けた機能の一覧）は残し、その前後に足す
    let mut o = system_context(s);
    let map = strategy_map_only(s, &[]);
    if !map.is_empty() {
        o.push_str(&map);
    }
    let ctxs: Vec<String> = s.context_map.as_ref().map(|d| d.value.contexts.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut feats: Vec<_> = s.features.iter().collect();
    feats.sort_by(|a, b| a.value.id.cmp(&b.value.id));
    for d in feats {
        let f = &d.value;
        let best = ctxs.iter().enumerate().map(|(i, c)| (i, f.requirements.iter().filter(|r| r.touches.as_ref().is_some_and(|t| &t.context == c)).count())).max_by_key(|(i, n)| (*n, usize::MAX - *i)).filter(|(_, n)| *n > 0).map(|(i, _)| i).unwrap_or(usize::MAX);
        groups.entry(best).or_default().push(format!("<li><span class=\"dim\">{}</span> {}</li>", esc(&f.id), esc(&f.title)));
    }
    let mut cols = String::new();
    for (i, items) in &groups {
        let (name, col) = if *i == usize::MAX { ("どのコンテキストにも関わらない".to_string(), "#999999") } else { (ctx_title(s, &ctxs[*i]), CTX_COLORS[*i % CTX_COLORS.len()]) };
        cols.push_str(&format!("<div class=\"fgrp\" style=\"--c:{col}\"><div class=\"fgh\">{}<span class=\"dim\"> の機能 {} 件</span></div><ul>{}</ul></div>", esc(&name), items.len(), items.join("")));
    }
    if !cols.is_empty() {
        o.push_str(&format!("<div class=\"fgrps\">{cols}</div><p class=\"lead2\">機能は、要求がいちばん多く関わるコンテキストの色で分けています。</p>"));
    }
    o.push_str(&use_case(s));
    o
}

// ---------------------------------------------------------------- 戦略設計

/// コンテキストと関係の図。コンテキストを輪に並べ、関係を矢印（値を渡す向き）で結ぶ。両方向の関係は、赤の破線で目立たせる。
fn strategy_fig(s: &Spec, qs: &[Question]) -> String {
    let mut html = strategy_map_only(s, qs);
    if html.is_empty() {
        return html;
    }
    html.push_str(&flow_strips(s, qs));
    html
}

fn strategy_map_only(s: &Spec, qs: &[Question]) -> String {
    map_core(s, qs, false)
}

/// 全文のページの区切りと関係の図。矢印の脇に、関係の ID と型と、渡す値の数を書く（下の表と行き来しなくてよいように）。
pub(super) fn relation_map(s: &Spec) -> String {
    map_core(s, &[], true)
}

fn map_core(s: &Spec, qs: &[Question], full: bool) -> String {
    let Some(d) = &s.context_map else { return String::new() };
    let ctxs = &d.value.contexts;
    let rels = &d.value.relations;
    if ctxs.is_empty() {
        return String::new();
    }
    let n = ctxs.len();
    // 全文の図は、矢印の脇に ID も書くので、箱どうしを離す
    let (wd, ht) = (if full { 900.0_f64 } else { 720.0 }, if n <= 2 { 200.0 } else if full { 460.0 } else { 380.0 });
    let (cx, cy) = (wd / 2.0, ht / 2.0);
    let (rx, ry) = (if n <= 2 { 200.0 } else if full { 320.0 } else { 240.0 }, if n <= 2 { 0.0 } else if full { 170.0 } else { 130.0 });
    let (bw, bh) = (178.0, 58.0);
    let pos: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n as f64 + if n == 4 { std::f64::consts::FRAC_PI_4 } else { 0.0 };
            if n <= 2 { (cx + if i == 0 { -rx } else { rx }, cy) } else { (cx + rx * a.cos(), cy + ry * a.sin()) }
        })
        .collect();
    let idx = |name: &str| ctxs.iter().position(|c| c.name == name);
    // 矩形の縁の点（中心から dir の向きに出たところ）
    let edge_pt = |(x, y): (f64, f64), (dx, dy): (f64, f64)| -> (f64, f64) {
        let tx = if dx.abs() < 1e-9 { f64::INFINITY } else { (bw / 2.0 + 4.0) / dx.abs() };
        let ty = if dy.abs() < 1e-9 { f64::INFINITY } else { (bh / 2.0 + 4.0) / dy.abs() };
        let t = tx.min(ty);
        (x + dx * t, y + dy * t)
    };
    let s7 = qs.iter().position(|q| q.rule == "S7").map(|i| i + 1);
    // 図の高さは、箱の位置に合わせて詰める（上下の余白を残さない）
    let ymin = pos.iter().map(|p| p.1).fold(f64::INFINITY, f64::min) - bh / 2.0 - 30.0;
    let ymax = pos.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max) + bh / 2.0 + 30.0;
    let (vy, ht) = (ymin, ymax - ymin);
    let mut o = format!(
        "<svg viewBox=\"0 {vy:.1} {wd} {ht:.1}\" class=\"fig pmap\" role=\"img\" aria-label=\"コンテキスト {n} つと関係 {} 件の図。矢印は値を渡す向き\"><defs>\
<marker id=\"pa\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"pah\"/></marker>\
<marker id=\"pw\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"pwh\"/></marker></defs>",
        rels.len()
    );
    // 何を渡すか（値の数）は、矢印のすぐ脇に書く（図の下の一覧と行き来させない）。
    // 文字は線の外側へ、文字の幅の分だけ離して置く（斜めの線でも文字が線に掛からない）
    let mut labels = String::new();
    // 置いた文字の場所（中心・幅・高さ）。交差する矢印の文字どうしが重ならないよう、空いている所を選ぶ
    let mut placed: Vec<(f64, f64, f64, f64)> = vec![];
    let mut tpls: Vec<(String, String)> = vec![];
    for r in rels.iter() {
        let (Some(u), Some(dn)) = (idx(&r.upstream), idx(&r.downstream)) else { continue };
        if u == dn {
            continue;
        }
        let both = rels.iter().any(|b| b.upstream == r.downstream && b.downstream == r.upstream);
        let (p, q) = (pos[u], pos[dn]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let (ux, uy) = (dx / len, dy / len);
        // 両方向の 2 本は、少しずらして並べる
        let off = if both { 9.0 } else { 0.0 };
        let (ox, oy) = (-uy * off, ux * off);
        let a = edge_pt(p, (ux, uy));
        let b = edge_pt(q, (-ux, -uy));
        let (x1, y1, x2, y2) = (a.0 + ox, a.1 + oy, b.0 + ox, b.1 + oy);
        let cls = if both { "pe warn" } else { "pe" };
        let mk = if both { "pw" } else { "pa" };
        let layer = if both { 3 } else { 2 };
        let kk = format!("rel:{} ctx:{} ctx:{}", r.id, r.upstream, r.downstream);
        let wa = if both { " data-warn=\"1\"" } else { "" };
        o.push_str(&format!("<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" class=\"{cls}\" marker-end=\"url(#{mk})\" data-l=\"{layer}\" data-k=\"{}\"{wa}/>", esc(&kk)));
        tpls.push((format!("rel:{}", r.id), rel_tpl(s, r, both)));
        let text = format!("値 {} 個", r.carries.len());
        let head = if full { r.id.clone() } else { String::new() };
        let wof = |x: &str| x.chars().map(|c| if c.is_ascii() { 7.0 } else { 12.5 }).sum::<f64>();
        let tw = if full { wof(&head) + wof(&text) + 25.0 } else { wof(&text) };
        let th = 14.0;
        // 線の法線（両方向なら、ずらした側＝外側）
        let (nx, ny) = (-uy, ux);
        let reach = 6.0 + (nx.abs() * tw / 2.0) + (ny.abs() * th / 2.0);
        let at = |t: f64| (x1 + (x2 - x1) * t + nx * reach, y1 + (y2 - y1) * t + ny * reach);
        let free = |(x, y): &(f64, f64)| {
            placed.iter().all(|(px, py, pw, ph)| (x - px).abs() > (tw + pw) / 2.0 + 6.0 || (y - py).abs() > (th + ph) / 2.0 + 4.0)
        };
        let (mx, my) = [0.5, 0.32, 0.68, 0.22, 0.78].into_iter().map(at).find(free).unwrap_or_else(|| at(0.5));
        placed.push((mx, my, tw, th));
        let lc = if both { "plbl warn" } else { "plbl" };
        let body = if full { format!("{}（{text}）", esc(&head)) } else { text.clone() };
        labels.push_str(&format!("<text x=\"{mx:.1}\" y=\"{:.1}\" class=\"{lc}\" data-l=\"{layer}\" data-k=\"{}\"{wa}>{body}</text>", my + 4.5, esc(&kk)));
    }
    for (i, c) in ctxs.iter().enumerate() {
        let (x, y) = pos[i];
        let col = CTX_COLORS[i % CTX_COLORS.len()];
        let title = if c.title.is_empty() { c.name.clone() } else { c.title.clone() };
        tpls.push((format!("ctx:{}", c.name), ctx_tpl(s, &c.name)));
        o.push_str(&format!("<g data-l=\"1\" data-k=\"ctx:{}\">", esc(&c.name)));
        o.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{bw}\" height=\"{bh}\" rx=\"10\" class=\"pnode\" style=\"stroke:{col}\"/><rect x=\"{:.1}\" y=\"{:.1}\" width=\"8\" height=\"{bh}\" rx=\"4\" style=\"fill:{col}\"/>\
<text x=\"{:.1}\" y=\"{:.1}\" class=\"pnt\" style=\"font-size:{:.1}px\">{}</text><text x=\"{:.1}\" y=\"{:.1}\" class=\"pnn\">{}</text>",
            x - bw / 2.0,
            y - bh / 2.0,
            x - bw / 2.0,
            y - bh / 2.0,
            x + 4.0,
            y - 3.0,
            fit(&title, bw - 24.0, 17.0),
            esc(&title),
            x + 4.0,
            y + 17.0,
            esc(&c.name)
        ));
        o.push_str("</g>");
    }
    o.push_str(&labels);
    o.push_str("</svg>");
    let both_n = rels.iter().filter(|a| rels.iter().any(|b| b.upstream == a.downstream && b.downstream == a.upstream)).count() / 2;
    let warn = if both_n > 0 {
        format!(
            "<span class=\"lg warn\">⇄ 赤の破線</span>は両方向の関係（{both_n} 組）。両方向の関係にした 2 つのコンテキストは、互いのコードを参照してよいことになり、sdh コマンドは、その参照を境界の違反（CONTEXT-BOUNDARY）として報告しません{}。要求を送る向きと結果を返す向きを別の関係として数えるので、要求と結果をやり取りする 2 つのコンテキストは両方向になります。",
            s7.map(|n| format!("（<a href=\"#q-{n}\">決めること {n}</a> で確認する）")).unwrap_or_default()
        )
    } else {
        String::new()
    };
    // 層：1 コンテキスト → 2 関係の向き → 3 両方向（あれば）→ 4 流れを動かす（流れがあれば）
    let one = rels.iter().filter(|a| !rels.iter().any(|b| b.upstream == a.downstream && b.downstream == a.upstream)).count();
    let mut layers: Vec<(String, String)> = vec![
        ("コンテキスト".into(), super::interact::span(s, &format!("業務を <b>{n} つのコンテキスト</b>に分けています。コンテキストごとに、用語と規則を持ちます。箱にマウスを載せると、そのコンテキストの責務が右に出ます。"), &format!("業務を{n}つのコンテキストに分けています。コンテキストごとに、使う用語と規則を決めています。"))),
        ("関係の向き".into(), super::interact::span(s, &format!("コンテキストどうしは、<b>矢印の向きにだけ</b>値を渡します（片方向の関係 {one} 件）。脇の{}は渡す値の数です。矢印にマウスを載せると、何を渡すかが出ます。", if full { "文字は関係の ID と、" } else { "数" }), &format!("コンテキストのあいだでは、矢印の向きにだけ値を渡します。片方向の関係は{one}件です。"))),
    ];
    if both_n > 0 {
        layers.push(("両方向の関係".into(), super::interact::span(s, &warn, "赤い破線は、両方向の関係です。両方向にした2つのコンテキストは、互いのコードを参照してよく、sdhコマンドは、その参照を違反として報告しません。")));
    }
    let mut bar = String::new();
    let mut tail = String::new();
    let mut attrs = String::new();
    if !s.flows.is_empty() {
        let fl = layers.len() + 1;
        layers.push((
            "流れを再生".into(),
            super::interact::span(s, "値がコンテキストからコンテキストへ<b>やり取りされる順番</b>を、マーカーの移動と音で示します。流れを選んで「▶ 再生」を押してください。つまみを動かすと、1 手順ずつ前後に移れます。", "流れを選んで再生を押すと、値をやり取りする順番を、マーカーの移動で示します。"),
        ));
        let opts: String = s.flows.iter().map(|d| format!("<option value=\"{}\">{} {}</option>", esc(&d.value.id), esc(&d.value.id), esc(&super::head_of(&d.value.title, 24)))).collect();
        bar = format!("<span class=\"iflow-ui\" data-l=\"{fl}\" data-only><select class=\"iflow-sel\" aria-label=\"流れを選ぶ\">{opts}</select><button type=\"button\" class=\"iflow-p\">▶ 再生</button><input type=\"range\" class=\"iflow-r\" min=\"0\" max=\"1\" value=\"0\" aria-label=\"流れの手順\"></span>");
        let posj: Vec<String> = ctxs.iter().enumerate().map(|(i, c)| format!("{}:[{:.1},{:.1}]", super::interact::js(&c.name), pos[i].0, pos[i].1)).collect();
        let flj: Vec<String> = s.flows.iter().map(|d| flow_json(s, &d.value)).collect();
        tail = format!("<script type=\"application/json\" class=\"iflows\">{{\"pos\":{{{}}},\"flows\":[{}]}}</script>", posj.join(","), flj.join(","));
        attrs = format!(" data-flow-layer=\"{fl}\"");
    }
    super::interact::render(super::interact::Fig {
        layers,
        bar,
        stage: o,
        hint: String::new(),
        tpls,
        tail,
        caption: format!("コンテキスト {n} つと、コンテキストどうしの関係 {} 件。図の上のボタンで、表示する範囲を切り替えます。", rels.len()),
        attrs: format!("{attrs} data-g=\"ctx\""),
    })
}

/// 流れ 1 本を、動く図の JSON にする（手順ごとの説明の HTML つき）。
fn flow_json(s: &Spec, fl: &crate::spec::Flow) -> String {
    let rels = s.context_map.as_ref().map(|d| d.value.relations.clone()).unwrap_or_default();
    let conv_of = |ctx: &str| -> String {
        s.models
            .iter()
            .find(|d| d.value.context == ctx)
            .and_then(|d| d.value.value_objects.iter().find(|vo| vo.name == fl.carries))
            .map(|vo| vo.convention.iter().map(|(k, v)| format!("<span class=\"icode\">{} = {}</span> ", esc(k), esc(v))).collect::<String>())
            .unwrap_or_default()
    };
    let mut steps = vec![];
    let mut prev = String::new();
    let notes = super::html::flow_step_notes(s, &fl.id);
    for (i, st) in fl.steps.iter().enumerate() {
        let mut h = String::new();
        if i == 0 {
            // 何の流れかを、最初に言う
            h.push_str(&super::interact::line(s, &format!("<span class=\"dim\">流れ：{}</span>", esc(&fl.title)), &format!("{}、という流れです。", fl.title)));
        }
        h.push_str(&super::interact::line(s, &format!("<b>{}</b>", esc(&ctx_title(s, &st.context))), &format!("手順{}。{}です。", i + 1, ctx_title(s, &st.context))));
        let mut warn = false;
        if i > 0 && !st.via.is_empty() {
            let r = rels.iter().find(|r| r.id == st.via);
            warn = r.is_some_and(|r| rels.iter().any(|b| b.upstream == r.downstream && b.downstream == r.upstream));
            h.push_str(&super::interact::line(s, &format!("{} から、関係 {}{} で受け取ります。", esc(&ctx_title(s, &prev)), esc(&st.via), r.map(|r| format!("（{}）", esc(super::html::pattern_text(&r.pattern)))).unwrap_or_default()), &format!("{}から受け取ります。", ctx_title(s, &prev))));
        } else if i == 0 {
            h.push_str(&super::interact::line(s, "ここから始まります。", "ここから始まります。"));
        }
        // 手順が何をするか：仕様の書き手が手順に書いた注記。無ければ、通る関係の注記
        let mut what = notes.get(i).map(|ns| super::html::notes_text(ns)).unwrap_or_default();
        if what.is_empty() && i > 0 && !st.via.is_empty() {
            what = super::html::notes_text(&super::html::relation_notes(s, &st.via));
        }
        if !what.is_empty() {
            h.push_str(&super::interact::line(s, &format!("<span class=\"iwhat\">{}</span>", esc(&what)), &what));
        }
        if !st.produces.is_empty() {
            h.push_str(&super::interact::line(s, &format!("ここで作るもの：{}", esc(&st.produces)), &format!("ここで、{}を作ります。", super::html::term_of(s, &st.produces))));
        }
        let c = conv_of(&st.context);
        if !c.is_empty() {
            h.push_str(&format!("<p>値「{}」の、このコンテキストでの書き方：<br>{c}</p>", super::html::term_of(s, &fl.carries)));
        }
        steps.push(format!("{{\"c\":{},\"v\":{},\"w\":{},\"h\":{}}}", super::interact::js(&st.context), super::interact::js(&st.via), warn, super::interact::js(&h)));
        prev = st.context.clone();
    }
    let end = format!("終点まで進みました。この経路で守る通しの約束は {} 件です。", fl.end_to_end.len());
    format!("{{\"id\":{},\"t\":{},\"e\":{},\"end\":{},\"steps\":[{}]}}", super::interact::js(&fl.id), super::interact::js(&fl.title), super::interact::js(&end), super::interact::say_json(s, &format!("最後まで値をやり取りしました。この流れで守る通しの約束は{}件です。", fl.end_to_end.len())), steps.join(","))
}

/// 流れの帯（small multiples）。流れごとに、通るコンテキストを色のラベルで左から並べる。決めることが指す流れには印を付ける。
fn flow_strips(s: &Spec, qs: &[Question]) -> String {
    if s.flows.is_empty() {
        return String::new();
    }
    let s5 = qs.iter().position(|q| q.rule == "S5").map(|i| i + 1);
    let s5_ids: Vec<String> = qs.iter().filter(|q| q.rule == "S5").flat_map(|q| q.items.iter().map(|(k, _)| k.split(['：', '（']).next().unwrap_or("").to_string())).collect();
    let mut rows = String::new();
    let on_sheet = !qs.is_empty();
    for d in &s.flows {
        let f = &d.value;
        // 要判断事項の一覧では、決めることに関わる流れだけを出す（全部の流れは概要で見る）
        if on_sheet && !s5_ids.contains(&f.id) {
            continue;
        }
        let mut chain = String::new();
        let mut last = "";
        for (i, st) in f.steps.iter().enumerate() {
            if st.context == last {
                continue;
            }
            if i > 0 {
                chain.push_str("<span class=\"fa\">→</span>");
            }
            chain.push_str(&format!("<span class=\"chip\" style=\"--c:{}\">{}</span>", ctx_color(s, &st.context), esc(&ctx_title(s, &st.context))));
            last = &st.context;
        }
        let flag = if s5_ids.contains(&f.id) { s5.map(|n| format!(" <a class=\"cat watch\" href=\"#q-{n}\">⚠ 決めること {n}：コンテキストをまたがない</a>")).unwrap_or_default() } else { String::new() };
        rows.push_str(&format!(
            "<li><span class=\"fid\">{}<br><button type=\"button\" class=\"iplay\" data-play-flow=\"{}\" title=\"上の図で、値がやり取りされる順番を再生する\">▶ 図で再生</button></span><span class=\"fti\">{}</span><span class=\"fch\">{chain}</span><span class=\"fn\">約束 {} 件</span>{flag}</li>",
            esc(&f.id),
            esc(&f.id),
            esc(&super::head_of(&f.title, 30)),
            f.end_to_end.len()
        ));
    }
    if rows.is_empty() {
        return String::new();
    }
    let head = if on_sheet { "決めることに関わる流れ（全部の流れは概要で見る）".to_string() } else { format!("流れ {} 本：値を、どのコンテキストの順にやり取りするか", s.flows.len()) };
    format!("<div class=\"flows\"><div class=\"glance-h\">{head}</div><ul>{rows}</ul></div>")
}

// ---------------------------------------------------------------- 戦術設計

/// コンテキストごとのカード。集約の名前と、不変条件・方針の数を小さな棒で示す。違う理由の要素があるコンテキストには印を付ける。
fn model_fig(s: &Spec, v: &View, qs: &[Question]) -> String {
    let odd_q = qs.iter().position(|q| q.rule == "M2").map(|i| i + 1);
    let common = super::common_rationale(super::bundle_rationales(s, &v.files).iter().map(String::as_str));
    let ms: Vec<_> = s.models.iter().filter(|d| v.files.iter().any(|(p, _)| p == &d.path)).collect();
    if ms.is_empty() {
        return String::new();
    }
    let max = ms.iter().map(|d| d.value.aggregates.iter().map(|a| a.invariants.len()).sum::<usize>().max(d.value.policies.len())).max().unwrap_or(1).max(1);
    let mut cards = String::new();
    for d in &ms {
        let m = &d.value;
        // 要判断事項の一覧では、決めることに関わるコンテキスト（違う理由の要素があるコンテキスト）だけを出す
        if !qs.is_empty() {
            let has_odd = m.aggregates.iter().flat_map(|a| a.invariants.iter().map(|i| i.rationale.as_str())).chain(m.policies.iter().map(|p| p.rationale.as_str())).any(|r| super::classify(r, common.as_deref()) == super::Why::Other);
            if !has_odd {
                continue;
            }
        }
        let col = ctx_color(s, &m.context);
        let invs: usize = m.aggregates.iter().map(|a| a.invariants.len()).sum();
        let odd = m.aggregates.iter().flat_map(|a| a.invariants.iter().map(|i| i.rationale.as_str())).chain(m.policies.iter().map(|p| p.rationale.as_str())).filter(|r| super::classify(r, common.as_deref()) == super::Why::Other).count();
        let aggs: String = m.aggregates.iter().map(|a| format!("<span class=\"agg\">{}</span>", super::html::term_of(s, &a.name))).collect();
        let bar = |n: usize| format!("<span class=\"bar\"><span style=\"width:{:.0}%\"></span></span>", n as f64 * 100.0 / max as f64);
        let flag = if odd > 0 {
            match odd_q {
                Some(n) => format!("<a class=\"cat check\" href=\"#q-{n}\">違う理由 {odd} 件 → 決めること {n}</a>"),
                None => format!("<span class=\"cat check\">違う理由 {odd} 件</span>"),
            }
        } else {
            String::new()
        };
        cards.push_str(&format!(
            "<div class=\"mcard\" style=\"--c:{col}\"><div class=\"mh\">{}<span class=\"dim\"> {}</span>{flag}</div><div class=\"aggs\">{}</div>\
<div class=\"mrow\"><span>不変条件</span>{}<b>{invs}</b></div><div class=\"mrow\"><span>方針</span>{}<b>{}</b></div></div>",
            esc(&ctx_title(s, &m.context)),
            esc(&m.context),
            if aggs.is_empty() { "<span class=\"dim\">集約なし</span>".into() } else { aggs },
            bar(invs),
            bar(m.policies.len()),
            m.policies.len()
        ));
    }
    if cards.is_empty() {
        return String::new();
    }
    let cap = if qs.is_empty() { "コンテキストごとの、集約（一緒に扱うまとまり）と、ルールの数。棒の長さは数の多さです。" } else { "違う理由で決めた要素があるコンテキストだけを出しています（全部のコンテキストは概要で見る）。" };
    figure(&format!("<div class=\"mcards\">{cards}</div>"), cap)
}

// ---------------------------------------------------------------- 機能仕様

/// 機能 × コンテキストの濃淡図。色の濃さは、そのコンテキストに関わる要求の数。右端に、その機能に関わる決めることの番号を出す。
fn feature_fig(s: &Spec, v: &View, qs: &[Question]) -> String {
    let feats: Vec<_> = s.features.iter().filter(|d| v.files.iter().any(|(p, _)| p == &d.path)).collect();
    let ctxs: Vec<String> = s.context_map.as_ref().map(|d| d.value.contexts.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    if feats.is_empty() || ctxs.is_empty() {
        return String::new();
    }
    // 決めることが指す要素（REQ-xxxx-yy・FEAT-xxxx）から、機能ごとの決めることの番号を集める
    let re = regex::Regex::new(r"(?:REQ|FEAT|AC)-([0-9]{4})").expect("正規表現");
    let mut hits: BTreeMap<String, Vec<(usize, Cat)>> = BTreeMap::new();
    for (i, q) in qs.iter().enumerate() {
        if q.items.len() > 30 {
            continue;
        }
        for (k, _) in &q.items {
            if let Some(m) = re.captures(k) {
                let fid = s.features.iter().map(|d| d.value.id.as_str()).find(|id| crate::spec::id_core(id) == format!("FEAT-{}", &m[1])).unwrap_or("").to_string();
                let e = hits.entry(fid).or_default();
                if !e.iter().any(|(n, _)| *n == i + 1) {
                    e.push((i + 1, cat(q)));
                }
            }
        }
    }
    let max = feats.iter().flat_map(|d| ctxs.iter().map(move |c| d.value.requirements.iter().filter(|r| r.touches.as_ref().is_some_and(|t| &t.context == c)).count())).max().unwrap_or(1).max(1);
    let head: String = ctxs.iter().map(|c| format!("<th style=\"--c:{}\" class=\"hc\" data-k=\"ctx:{}\">{}</th>", ctx_color(s, c), esc(c), esc(&ctx_title(s, c)))).collect();
    let mut tpls: Vec<(String, String)> = ctxs.iter().map(|c| (format!("ctx:{c}"), ctx_tpl(s, c))).collect();
    let with_q = !qs.is_empty();
    let mut rows = String::new();
    for d in &feats {
        let f = &d.value;
        // 要判断事項の一覧では、決めることに関わる機能の行だけを出す（全部の機能は概要で見る）
        if with_q && !hits.contains_key(&f.id) {
            continue;
        }
        let cells: String = ctxs
            .iter()
            .map(|c| {
                let rs: Vec<&crate::spec::Requirement> = f.requirements.iter().filter(|r| r.touches.as_ref().is_some_and(|t| &t.context == c)).collect();
                let n = rs.len();
                if n == 0 {
                    "<td class=\"hm0\"></td>".to_string()
                } else {
                    let li: String = rs.iter().take(8).map(|r| format!("<li><span class=\"dim\">{}</span> {}</li>", esc(&r.id), esc(&super::head_of(&r.ears, 50)))).collect();
                    let more = if n > 8 { format!("<p class=\"dim\">ほか {} 件</p>", n - 8) } else { String::new() };
                    let short: String = f.title.split(['（', '(']).next().unwrap_or(&f.title).trim().to_string();
                    tpls.push((format!("cell:{}:{c}", f.id), format!("{}<ul>{li}</ul>{more}", super::interact::line(s, &format!("<b>{}</b> × <b>{}</b>：このコンテキストに関わる要求 {n} 件", esc(&super::head_of(&f.title, 30)), esc(&ctx_title(s, c))), &format!("{short}の要求のうち、{}に関わるものは{n}件です。一覧は画面にあります。", ctx_title(s, c))))));
                    format!("<td class=\"hm\" style=\"--c:{};--p:{:.0}%\" data-k=\"cell:{}:{c} feat:{} ctx:{c}\">{n}</td>", ctx_color(s, c), 18.0 + 70.0 * n as f64 / max as f64, esc(&f.id), esc(&f.id))
                }
            })
            .collect();
        let marks: String = hits
            .get(&f.id)
            .map(|v| v.iter().map(|(n, c)| format!("<a class=\"qb {}\" href=\"#q-{n}\">{}{n}</a>", if *c == Cat::Watch { "watch" } else { "check" }, if *c == Cat::Watch { "⚠" } else { "" })).collect())
            .unwrap_or_default();
        let mcol = if with_q { format!("<td class=\"hq\">{marks}</td>") } else { String::new() };
        tpls.push((format!("feat:{}", f.id), feat_tpl(s, f)));
        rows.push_str(&format!("<tr><th class=\"hf\" data-k=\"feat:{}\"><a href=\"{}\">{}</a> <span class=\"dim\">{}</span></th>{cells}{mcol}</tr>", esc(&f.id), super::html::detail_href(&v.bundle, &f.id, ""), esc(&f.id), esc(&super::head_of(&f.title, 22))));
    }
    let stage = format!("<div class=\"scroll\"><table class=\"heat\"><thead><tr><th></th>{head}{}</tr></thead><tbody>{rows}</tbody></table></div>", if with_q { "<th class=\"hq\">決めること</th>" } else { "" });
    let cap = if with_q { "決めることに関わる機能だけを出しています（全部の機能は概要で見る）。列がコンテキストで、色が濃いほど、そのコンテキストに関わる要求が多い。右端の番号は、その機能に関わる決めること（⚠ は気になる所）。" } else { "行が機能、列がコンテキスト。色が濃いほど、そのコンテキストに関わる要求が多い（数は要求の数）。機能の ID から、その機能の全文を開けます。" };
    super::interact::render(super::interact::Fig {
        layers: vec![],
        bar: String::new(),
        stage,
        hint: "マス目にマウスを載せると、その機能がそのコンテキストに関わる<b>要求の内容</b>が出ます。列の見出し（コンテキスト）にマウスを載せるとその列が、機能の名前にマウスを載せるとその行を強調します。".into(),
        tpls,
        tail: String::new(),
        caption: cap.into(),
        attrs: " data-g=\"heat\"".into(),
    })
}

// ---------------------------------------------------------------- 実装と検証

/// 合否のメーター。全体の数を大きく出し、合格・不合格・未実行・結果なしを 1 本の棒で示す。確かめが要る項目があれば、棒のすぐ横に出す。
fn verify_fig(s: &Spec, v: &View, qs: &[Question]) -> String {
    let Some(vi) = &v.verify else { return String::new() };
    let acs: Vec<&str> = s.features.iter().flat_map(|d| d.value.acceptance.iter().map(|a| a.id.as_str())).collect();
    let Some(rc) = &vi.receipt else {
        return figure("<div class=\"meter none\"><b>受領証がありません</b></div>", "テストの受領証（sdh attest）がまだ無いので、合否を出せません。");
    };
    let get = |st: &str| acs.iter().filter(|a| rc.results.get(**a).map(String::as_str) == Some(st)).count();
    let (pass, fail, not_run) = (get("pass"), get("fail"), get("not_run"));
    let none = acs.len().saturating_sub(pass + fail + not_run);
    let pct = |n: usize| n as f64 * 100.0 / acs.len().max(1) as f64;
    let caution = qs.iter().position(|q| matches!(q.rule, "V6" | "V2" | "V5")).map(|i| format!("<p class=\"mcaut\">⚠ この数には確認が要る箇所があります → <a href=\"#q-{}\">決めること {}</a></p>", i + 1, i + 1)).unwrap_or_default();
    let bar = format!(
        "<div class=\"meter ianim\"><div class=\"mbig\"><b data-count=\"{pass}\">{pass}</b> / {} 件 合格</div><div class=\"mbar\" role=\"img\" aria-label=\"合格 {pass}・不合格 {fail}・未実行 {not_run}・結果なし {none}\"><span class=\"p\" style=\"width:{:.2}%\"></span><span class=\"f\" style=\"width:{:.2}%\"></span><span class=\"n\" style=\"width:{:.2}%\"></span><span class=\"z\" style=\"width:{:.2}%\"></span></div>\
<div class=\"mleg\"><span class=\"p\">✓ 合格 {pass}</span><span class=\"f\">× 不合格 {fail}</span><span class=\"n\">－ 未実行 {not_run}</span><span class=\"z\">？ 結果なし {none}</span></div>{caution}</div>",
        acs.len(),
        pct(pass),
        pct(fail),
        pct(not_run),
        pct(none)
    );
    figure(&bar, "受入基準（合格の条件）ごとのテストの結果。色だけでなく、記号（✓ × － ？）でも区別しています。")
}

/// 品質の指標（合格の根拠・カバレッジ・静的解析）。数を大きく出し、コンテキストごとの割合を帯で見せる。全部の一覧は全文の「品質の指標」に置く。
fn quality_fig(s: &Spec, v: &View) -> String {
    let Some(rc) = v.verify.as_ref().and_then(|vi| vi.receipt.as_ref()) else { return String::new() };
    let full = super::html::detail_href(&v.bundle, "quality", "");
    let (with, all) = super::html::evidence_count(s, rc);
    let ev = format!(
        "<div class=\"qcard\"><div class=\"qh\">合格の根拠</div><div class=\"mbig\"><b data-count=\"{with}\">{with}</b> / {all} 件</div><p>テストが、確認した実際の値を出力し、受領証に残っている受入基準の数。{}</p></div>",
        if with < all { "<span class=\"whymiss\">残りは、何を確認して合格としたかを辿れません。</span>" } else { "" }
    );
    let cov = match &rc.coverage {
        None => "<div class=\"qcard\"><div class=\"qh\">カバレッジ</div><p class=\"whymiss\">記録していません（sdh attest --coverage）。</p></div>".to_string(),
        Some(c) => {
            let (a, b) = c.total();
            let p = if b == 0 { 0.0 } else { a as f64 * 100.0 / b as f64 };
            let mut by: BTreeMap<String, (u64, u64)> = BTreeMap::new();
            for (f, (x, y)) in &c.files {
                let e = by.entry(super::html::ctx_of_file(s, f)).or_default();
                e.0 += x;
                e.1 += y;
            }
            let rows: String = by
                .iter()
                .map(|(cx, (x, y))| {
                    let q = if *y == 0 { 0.0 } else { *x as f64 * 100.0 / *y as f64 };
                    let name = if cx.is_empty() { "割り当てなし".to_string() } else { ctx_title(s, cx) };
                    format!("<div class=\"qrow\"><span class=\"qn\">{}</span><span class=\"qbar\"><span style=\"width:{q:.1}%;background:{}\"></span></span><span class=\"qv\">{q:.1}%</span></div>", esc(&name), if cx.is_empty() { "var(--mut)" } else { ctx_color(s, cx) })
                })
                .collect();
            format!("<div class=\"qcard\"><div class=\"qh\">カバレッジ</div><div class=\"mbig\"><b>{p:.1}</b>%</div><p>テストで実行された{}の割合（{a} / {b}）。コンテキストごと：</p>{rows}</div>", if c.unit == "statements" { "文" } else { "行" })
        }
    };
    let lint = match &rc.lint {
        None => "<div class=\"qcard\"><div class=\"qh\">静的解析</div><p class=\"whymiss\">記録していません（sdh attest --lint）。</p></div>".to_string(),
        Some(l) => {
            let n = |lv: &str| l.findings.iter().filter(|f| f.level == lv).count();
            format!(
                "<div class=\"qcard\"><div class=\"qh\">静的解析</div><div class=\"mbig\"><b data-count=\"{}\">{}</b> 件</div><p>{}。error {}・warning {}・note {}。</p></div>",
                l.findings.len(),
                l.findings.len(),
                esc(&l.tools.join("・")),
                n("error"),
                n("warning"),
                n("note")
            )
        }
    };
    figure(&format!("<div class=\"qgrid\">{ev}{cov}{lint}</div>"), &format!("コードの品質の指標。どれも sdh attest が受領証に残したもの。ファイルごとの割合と、指摘の一覧は<a href=\"{full}\">全文の「品質の指標」</a>にあります。"))
}

// ---------------------------------------------------------------- 例え

/// 工程ごとの主な言葉を、例えで先に示す（例え・似ている所・当てはまらない所）。
fn analogies(kind: &str) -> String {
    let set: &[(&str, &str, &str, &str)] = match kind {
        "field" => &[
            ("検査範囲", "健康診断の「受ける検査の一覧」", "何を検査し、何を検査しないかを、最初に決めておく。", "検査しないもの（検査対象外）にも、代わりにどう確認するかを書き添える。"),
            ("層", "建物の階", "上の階は下の階を使ってよいが、下の階は上の階を知らない（依存は一方向）。", "階の数は 4 つに決まっていて、どの階に置くかはフォルダーの場所で決まる。"),
            ("目視", "手書きの書類を読んで台帳に書き写す係", "機械で読めないファイルを読み、読んだ結果を出典（ファイルと行）付きで残す。", "読むのは人ではなく AI。だから人が 1〜2 件、元のファイルと照らして確認する。"),
        ],
        "strategy" => &[
            ("コンテキスト", "会社の部署", "同じ用語でも部署ごとに意味が違う（経理の「伝票」と倉庫の「伝票」）。コンテキストごとに用語と規則を持つ。", "部署どうしは自由に話せるが、コンテキストのコードは、宣言した関係の向きにしか参照できない。"),
            ("関係", "部署のあいだの書類のやり取りの窓口", "何を渡すか（値）と、どちらからどちらへ渡すか（向き）が決まっている。", "両方向に関係を作ると、どちらのコードからも相手のコードを参照できるようになり、分けた意味が小さくなる（図の赤の破線）。"),
            ("流れと通しの約束", "宅配便の追跡番号", "荷物（値）が部署から部署へ転送されても、最初から最後まで同じ番号で追える。", "追跡番号だけでなく、値の書き方や丸め方まで「ずれを許さない」と約束する（許容差）。"),
        ],
        "model" => &[
            ("集約", "銀行の口座", "残高と入出金の記録は、一緒に扱わないと辻褄が合わなくなる。そのまとまりが集約。", "お金とは限らない。そのシステムが管理する物（注文・予約・環境など）が、まとまりの単位になる。"),
            ("不変条件", "「残高はマイナスにならない」という口座のルール", "いつ見ても成り立っていなければならないルール。", "「〜のときだけ〜できる」のように、条件付きのルールも多い。"),
            ("方針", "窓口の手順書", "どの順に、何をするかを決める。", "結果としていつも成り立つこと（不変条件）とは分けて書く。手順を変えても不変条件は守る。"),
        ],
        "feature" => &[
            ("要求", "注文書の 1 行", "システムがしなければならないことを、1 つずつ書く。", "「〜とき、システムは〜しなければならない」の決まった形で書く。"),
            ("受入基準", "検品の合格条件", "前提・操作・結果が揃えば合格、と決めておく。", "確認するのは人ではなく自動のテスト。受入基準ごとに、その名前のテストが要る。"),
            ("共通の理由", "まとめての稟議（りんぎ）", "同じ理由のものを、1 つずつではなく、まとめて決裁する。", "まとめた中に別の判断（補足に書いた決定）が無いかは、別に確認する。"),
        ],
        "verify" => &[
            ("受領証", "検品の記録票", "いつ、どのコミットで、どの受入基準が合格したかを残す。", "記録したコマンドが、別の所で作った結果を読み込むと、その分は誰がどこで検品したか分からない。"),
            ("受入基準", "検品の合格条件", "前提・操作・結果が揃えば合格。", "1 つでも不合格や未実行があれば、承認できない。"),
            ("AI レビュー", "社内の別の担当者による下読み", "書いた AI とは別の AI が、食い違いや抜けを指摘する。", "指摘を直さずに残すこともある。残すなら、その理由を人が受け入れるかを決める。"),
        ],
        _ => &[],
    };
    if set.is_empty() {
        return String::new();
    }
    let cards: String = set
        .iter()
        .map(|(t, a, like, unlike)| format!("<div class=\"an\"><div class=\"an-t\">{}</div><div class=\"an-a\">例えるなら：<b>{}</b></div><div class=\"an-l\">✓ 似ている所：{}</div><div class=\"an-u\">× 当てはまらない所：{}</div></div>", esc(t), esc(a), esc(like), esc(unlike)))
        .collect();
    format!("<details class=\"ans\" open><summary>はじめての人へ：このページの主な用語を、例えで</summary><div class=\"an-g\">{cards}</div></details>")
}

// ---------------------------------------------------------------- 安全の組み合わせ

/// 安全に関わる設定（R7）が重なったときに何が起きるかを、段の図で見せる。
/// 一覧の 1 件ずつは「旧版どおり」でも、重なると隔離が弱まる。どの段が、この仕様の中にあるかを、件数と要求の ID で示す。
pub(super) fn security_chain(q: &Question) -> String {
    if q.rule != "R7" {
        return String::new();
    }
    // 要求の ID と、いつ効くか（要求の文の「〜とき」。無ければ「条件の書き出しなし」）
    let cond_of = |why: &str| -> String {
        let line = why.lines().find(|l| l.starts_with("何の要求か：")).or_else(|| why.lines().find(|l| l.starts_with("該当の箇所："))).unwrap_or("");
        let t = line.split_once('：').map(|x| x.1).unwrap_or("").trim_start_matches('…');
        match t.find("とき") {
            Some(i) => {
                let c: String = t[..i + "とき".len()].chars().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
                c.trim_start_matches(['、', '，']).to_string()
            }
            None => "いつも（要求の文に「〜とき」の条件が無い）".into(),
        }
    };
    let has = |w: &str| -> Vec<String> { q.items.iter().filter(|(k, _)| k.contains(w)).map(|(k, why)| format!("{}：{}", k.split('（').next().unwrap_or(k), cond_of(why))).collect() };
    // 段：権限の確認を飛ばす → root になれる → ホストに関わる
    let steps: Vec<(&str, &str, Vec<String>)> = vec![
        ("1", "AI が、権限の確認なしで動ける", [has("dangerously"), has("IS_SANDBOX")].concat()),
        ("2", "コンテナの中で、root（管理者）になれる", has("NOPASSWD")),
        ("3", "ホストのエンジンや資源を使える", [has("docker.sock"), has("--privileged"), has("label=disable")].concat()),
    ];
    let present: Vec<&(&str, &str, Vec<String>)> = steps.iter().filter(|(_, _, ids)| !ids.is_empty()).collect();
    if present.len() < 2 {
        return String::new();
    }
    let boxes: Vec<String> = steps
        .iter()
        .map(|(n, label, ids)| {
            let mut ids = ids.clone();
            ids.sort();
            ids.dedup();
            if ids.is_empty() {
                format!("<div class=\"sc off\"><b>{n}</b>{}<div class=\"sci\">この仕様には無い</div></div>", esc(label))
            } else {
                let li: String = ids.iter().map(|x| format!("<li>{}</li>", esc(x))).collect();
                format!("<div class=\"sc on\"><b>{n}</b>{}<ul class=\"sci\">{li}</ul></div>", esc(label))
            }
        })
        .collect();
    format!(
        "<div class=\"secchain\" role=\"img\" aria-label=\"安全に関わる設定が重なったときの条件\"><div class=\"sch\">重なると何が起きるか（1 件ずつの影響は小さくても、番号の付いた条件がそろうと隔離が弱まる）</div><div class=\"scr\">{}<span class=\"scar\">→</span><div class=\"sc res\">コンテナの中の AI が、<strong>ホストを操作できる</strong>おそれ</div></div><div class=\"scn\">それぞれの番号の条件に当たる要求と、有効になる条件（要求の文の「〜とき」）を出しています。すべての条件がそろって同時に有効になるなら、組み合わせても受け入れてよい理由（使う場面を絞る、など）が仕様にあるかを確認します。</div></div>",
        boxes.join("<span class=\"scar\">→</span>")
    )
}

// ---------------------------------------------------------------- UML 風の図（システム関連図・ユースケース図・ドメインモデル図・オブジェクト図）

/// 名前を「A、B、C」のように並べて聞かせる（多ければ、最初の数個と件数）。
fn say_list(names: &[String], max: usize) -> String {
    if names.len() <= max {
        names.join("、")
    } else {
        format!("{}など、{}つ", names[..max].join("、"), names.len())
    }
}

/// コンテキストの説明（動く図の説明の枠に出す）。1 行ごとに、見せる文と聞かせる文を組にする。
pub(super) fn ctx_tpl(s: &Spec, name: &str) -> String {
    use super::interact::line;
    let rels = s.context_map.as_ref().map(|d| d.value.relations.clone()).unwrap_or_default();
    let role = s.context_map.as_ref().and_then(|d| d.value.contexts.iter().find(|c| c.name == name)).map(|c| c.role.clone()).unwrap_or_default();
    let aggs: Vec<String> = s.models.iter().filter(|d| d.value.context == name).flat_map(|d| d.value.aggregates.iter().map(|a| super::html::term_of(s, &a.name))).collect();
    let outs: Vec<&crate::spec::Relation> = rels.iter().filter(|r| r.upstream == name).collect();
    let ins: Vec<&crate::spec::Relation> = rels.iter().filter(|r| r.downstream == name).collect();
    let reqs = s.features.iter().flat_map(|d| d.value.requirements.iter()).filter(|r| r.touches.as_ref().is_some_and(|t| t.context == name)).count();
    let feats = s.features.iter().filter(|d| d.value.requirements.iter().any(|r| r.touches.as_ref().is_some_and(|t| t.context == name))).count();
    let title = ctx_title(s, name);
    let mut o = line(s, &format!("<b>{}</b> <span class=\"dim\">{}</span>", esc(&title), esc(name)), &format!("{title}のコンテキストです。"));
    if !role.is_empty() {
        o.push_str(&line(s, &format!("役割：{}", esc(&role)), ""));
    }
    if !aggs.is_empty() {
        o.push_str(&line(s, &format!("集約：{}", aggs.join("・")), &format!("集約は{}つで、{}です。", aggs.len(), say_list(&aggs, 3))));
    }
    let names = |v: &[&crate::spec::Relation], up: bool| -> Vec<String> { v.iter().map(|r| ctx_title(s, if up { &r.upstream } else { &r.downstream })).collect() };
    let show = |v: &[&crate::spec::Relation], up: bool| -> String { if v.is_empty() { "なし".into() } else { v.iter().map(|r| format!("{}（{}）", esc(&ctx_title(s, if up { &r.upstream } else { &r.downstream })), esc(&r.id))).collect::<Vec<_>>().join("・") } };
    o.push_str(&line(s, &format!("値を渡す先：{}", show(&outs, false)), &if outs.is_empty() { "値を渡す先はありません。".to_string() } else { format!("値を渡す先は、{}です。", say_list(&names(&outs, false), 3)) }));
    o.push_str(&line(s, &format!("受け取る元：{}", show(&ins, true)), &if ins.is_empty() { "値を受け取る元はありません。".to_string() } else { format!("値を受け取る元は、{}です。", say_list(&names(&ins, true), 3)) }));
    if reqs > 0 {
        o.push_str(&line(s, &format!("このコンテキストに関わる要求：{reqs} 件（機能 {feats} 件）"), &format!("このコンテキストに関わる要求は{reqs}件で、機能は{feats}件です。")));
    }
    o
}

/// 関係の説明。
fn rel_tpl(s: &Spec, r: &crate::spec::Relation, both: bool) -> String {
    use super::interact::line;
    let (up, down) = (ctx_title(s, &r.upstream), ctx_title(s, &r.downstream));
    let pat = if super::html::pattern_text(&r.pattern).is_empty() { r.pattern.clone() } else { super::html::pattern_text(&r.pattern).to_string() };
    let chips: String = r.carries.iter().map(|c| format!("<span>{}</span>", super::html::term_of(s, c))).collect();
    let names: Vec<String> = r.carries.iter().map(|c| super::html::term_of(s, c)).collect();
    let mut o = line(s, &format!("<b>{} → {}</b> <span class=\"dim\">{}</span>", esc(&up), esc(&down), esc(&r.id)), &format!("{up}から{down}へ、値を渡す関係です。"));
    o.push_str(&line(s, &format!("型：{}", esc(&pat)), &format!("型は、{pat}です。")));
    o.push_str(&line(s, &format!("渡す値 {} 個：<div class=\"ichips\">{chips}</div>", r.carries.len()), &format!("渡す値は{}個で、{}です。", r.carries.len(), say_list(&names, 3))));
    if both {
        o.push_str(&line(
            s,
            "<span class=\"lg warn\">⇄ 逆向きの関係もあります（両方向）。この 2 つのコンテキストは互いのコードを参照してよいことになり、sdh コマンドは、その参照を境界の違反として報告しません。</span>",
            "逆向きの関係もあります。そのため、この2つのコンテキストのコードは互いを参照してよく、sdhコマンドは、その参照を違反として報告しません。",
        ));
    }
    let what = super::html::notes_text(&super::html::relation_notes(s, &r.id));
    if !what.is_empty() {
        o.push_str(&line(s, &format!("<span class=\"iwhat\">{}</span>", esc(&what)), &what));
    }
    if !r.rationale.trim().is_empty() {
        let why = super::head_of(&super::first_sentence(&r.rationale), 90);
        o.push_str(&line(s, &format!("<span class=\"dim\">理由：{}</span>", esc(&why)), &format!("理由は、{why}")));
    }
    o
}

/// 機能の説明（要求が関わるコンテキストの割合の帯つき）。
fn feat_tpl(s: &Spec, f: &crate::spec::Feature) -> String {
    use super::interact::line;
    let ctxs: Vec<String> = s.context_map.as_ref().map(|d| d.value.contexts.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let total = f.requirements.len().max(1);
    let mut bar = String::new();
    let mut leg = String::new();
    let mut top: Option<(String, usize)> = None;
    for c in &ctxs {
        let n = f.requirements.iter().filter(|r| r.touches.as_ref().is_some_and(|t| &t.context == c)).count();
        if n == 0 {
            continue;
        }
        if top.as_ref().is_none_or(|(_, k)| n > *k) {
            top = Some((ctx_title(s, c), n));
        }
        bar.push_str(&format!("<span style=\"width:{:.1}%;background:{}\"></span>", n as f64 * 100.0 / total as f64, ctx_color(s, c)));
        leg.push_str(&format!("<span><i style=\"background:{}\"></i>{} {n}</span>", ctx_color(s, c), esc(&ctx_title(s, c))));
    }
    let short: String = f.title.split(['（', '(']).next().unwrap_or(&f.title).trim().to_string();
    let mut o = line(s, &format!("<b>{}</b> <span class=\"dim\">{}</span>", esc(&f.title), esc(&f.id)), &format!("{short}の機能です。"));
    if f.purpose.trim().is_empty() {
        o.push_str(&line(s, "<span class=\"whymiss\">目的（何のための機能か）が書かれていません</span>", "この機能の目的は、まだ書かれていません。"));
    } else {
        let p = super::head_of(&f.purpose, 120);
        o.push_str(&line(s, &format!("何のため：{}", esc(&p)), &format!("目的は、{p}")));
    }
    o.push_str(&line(s, &format!("要求 {} 件・受入基準 {} 件", f.requirements.len(), f.acceptance.len()), &format!("要求は{}件、受入基準は{}件です。", f.requirements.len(), f.acceptance.len())));
    if !bar.is_empty() {
        let say = top.map(|(c, n)| format!("要求がいちばん多く関わるコンテキストは、{c}で、{n}件です。")).unwrap_or_default();
        o.push_str(&line(s, &format!("要求が関わるコンテキスト：<div class=\"ibarx\">{bar}</div><div class=\"ileg\">{leg}</div>"), &say));
    }
    o.push_str(&format!("<p><a href=\"{}\">この機能の全文を開く</a></p>", super::html::detail_href("feature", &f.id, "")));
    o
}

/// このシステムの呼び名（context-map.yaml の name）。書かれていなければ「このシステム」。
/// フォルダーやリポジトリの名前は使わない（ブランチごとのフォルダーでは main などになり、名前にならない）。
fn system_name(s: &Spec) -> String {
    super::system_name(s).unwrap_or_else(|| "このシステム".into())
}

/// 検査対象外の項目の、最初の括弧の中（例：「podman・docker・nerdctl」）。長ければ切る。
fn external_detail(item: &str) -> String {
    let first = super::first_sentence(item);
    let Some(a) = first.find(['（', '(']) else { return String::new() };
    let rest = &first[a + first[a..].chars().next().map(char::len_utf8).unwrap_or(1)..];
    let mut depth = 0usize;
    let mut out = String::new();
    for c in rest.chars() {
        match c {
            '（' | '(' => depth += 1,
            '）' | ')' if depth == 0 => break,
            '）' | ')' => depth -= 1,
            _ => {}
        }
        out.push(c);
    }
    if out.chars().count() > 30 {
        out = format!("{}…", out.chars().take(29).collect::<String>());
    }
    out
}

/// 検査対象外の項目の書き出しから、外のシステムの名前を取る（「コンテナエンジン（podman…）と…の振る舞い」→「コンテナエンジン」）。
fn external_name(item: &str) -> String {
    let first = super::first_sentence(item);
    let mut n: String = first.split(['（', '(', '、', '。']).next().unwrap_or(&first).trim().to_string();
    for suf in ["の内部の振る舞い", "側の振る舞い", "の振る舞い", "の作業を自動にする"] {
        if let Some(x) = n.strip_suffix(suf) {
            n = x.to_string();
        }
    }
    if n.chars().count() > 22 {
        n = format!("{}…", n.chars().take(21).collect::<String>());
    }
    n
}

fn actor_svg(x: f64, y: f64, label: &str) -> String {
    format!(
        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"64\" height=\"96\" rx=\"8\" class=\"uhit\"/><g class=\"uact\"><circle cx=\"{x}\" cy=\"{:.1}\" r=\"9\"/><line x1=\"{x}\" y1=\"{:.1}\" x2=\"{x}\" y2=\"{:.1}\"/><line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/><line x1=\"{x}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/><line x1=\"{x}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/></g><text x=\"{x}\" y=\"{:.1}\" class=\"ulbl\">{}</text>",
        x - 32.0, y - 40.0, y - 26.0, y - 17.0, y + 6.0, x - 14.0, y - 9.0, x + 14.0, y - 9.0, y + 6.0, x - 11.0, y + 24.0, y + 6.0, x + 11.0, y + 24.0, y + 42.0, esc(label)
    )
}

/// システム関連図（C4 の System Context に当たる図）。真ん中にこのシステム（中のコンテキストを並べる）、左に使う人、右に頼る外のシステム（検査対象外）。
/// 層：1 このシステム → 2 使う人 → 3 頼る外のもの。外のものにマウスを載せると、検査対象外の項目の全文と、検査しない理由を出す。
pub(super) fn system_context(s: &Spec) -> String {
    let ctxs: Vec<(String, String, &str)> = s.context_map.as_ref().map(|d| d.value.contexts.iter().map(|c| (c.name.clone(), ctx_title(s, &c.name), ctx_color(s, &c.name))).collect()).unwrap_or_default();
    let oofs: Vec<&crate::spec::OutOfField> = s.field.as_ref().map(|d| d.value.out_of_field.iter().collect()).unwrap_or_default();
    let exts: Vec<(String, String)> = oofs.iter().map(|o| (external_name(&o.item), external_detail(&o.item))).collect();
    if ctxs.is_empty() && exts.is_empty() {
        return String::new();
    }
    let feats = s.features.len();
    let sys = system_name(s);
    let (cw, chip_h) = (250.0_f64, 30.0_f64);
    let center_h = 56.0 + ctxs.len() as f64 * (chip_h + 6.0) + 10.0;
    let ext_h = 46.0_f64;
    let ext_total = exts.len() as f64 * (ext_h + 10.0) - 10.0;
    let h = center_h.max(ext_total).max(160.0) + 40.0;
    let w = 900.0_f64;
    let (cx0, cy0) = (230.0_f64, (h - center_h) / 2.0);
    let mut tpls: Vec<(String, String)> = vec![];
    let mut o = format!("<svg viewBox=\"0 0 {w} {h:.0}\" class=\"fig uml\" role=\"img\" aria-label=\"システム関連図\"><defs><marker id=\"ua\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"pah\"/></marker></defs>");
    // このシステム（層 1）
    o.push_str(&format!("<g data-l=\"1\"><rect x=\"{cx0}\" y=\"{cy0:.1}\" width=\"{cw}\" height=\"{center_h:.1}\" rx=\"10\" class=\"usys\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"usyst\">{}</text><text x=\"{:.1}\" y=\"{:.1}\" class=\"usyss\">このシステム（sdh が検査する範囲）</text></g>", cx0 + cw / 2.0, cy0 + 24.0, esc(&sys), cx0 + cw / 2.0, cy0 + 42.0));
    for (i, (name, t, col)) in ctxs.iter().enumerate() {
        let y = cy0 + 52.0 + i as f64 * (chip_h + 6.0);
        o.push_str(&format!("<g data-l=\"1\" data-k=\"ctx:{}\"><rect x=\"{:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{chip_h}\" rx=\"6\" style=\"fill:{col};fill-opacity:.14;stroke:{col}\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"uchip\" style=\"font-size:{:.1}px\">{}</text></g>", esc(name), cx0 + 16.0, cw - 32.0, cx0 + cw / 2.0, y + 20.0, fit(t, cw - 48.0, 14.0), esc(t)));
        tpls.push((format!("ctx:{name}"), ctx_tpl(s, name)));
    }
    // 使う人（層 2）
    let ay = h / 2.0;
    o.push_str(&format!("<g data-l=\"2\" data-k=\"actor\">{}<line x1=\"95\" y1=\"{ay:.1}\" x2=\"{cx0}\" y2=\"{ay:.1}\" class=\"uline\" marker-end=\"url(#ua)\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"uel\">機能 {feats} 件を使う</text></g>", actor_svg(70.0, ay, "利用者"), (95.0 + cx0) / 2.0, ay - 8.0));
    let mut fl: Vec<_> = s.features.iter().collect();
    fl.sort_by(|a, b| a.value.id.cmp(&b.value.id));
    let li: String = fl.iter().map(|d| format!("<li>{}</li>", esc(&super::head_of(&d.value.title, 30)))).collect();
    tpls.push(("actor".into(), format!("{}<ul>{li}</ul>", super::interact::line(s, &format!("<b>利用者</b>：{} の機能 {feats} 件を使います。", esc(&sys)), &format!("利用者は、{sys}の機能を{feats}件使います。一覧は画面にあります。")))));
    // 外のシステム（層 3）。箱の中に、名前と、何のことか（検査対象外の項目の括弧の中）を書く
    let ex0 = 580.0_f64;
    let ey0 = (h - ext_total) / 2.0;
    for (i, (n, det)) in exts.iter().enumerate() {
        let y = ey0 + i as f64 * (ext_h + 10.0);
        let ew = 300.0_f64;
        o.push_str(&format!("<g data-l=\"3\" data-k=\"ext:{i}\">"));
        o.push_str(&format!("<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{ex0}\" y2=\"{:.1}\" class=\"uline dash\" marker-end=\"url(#ua)\"/>", cx0 + cw, cy0 + center_h / 2.0, y + ext_h / 2.0));
        o.push_str(&format!("<rect x=\"{ex0}\" y=\"{y:.1}\" width=\"{ew}\" height=\"{ext_h}\" rx=\"6\" class=\"uext\"/>"));
        if det.is_empty() {
            o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" class=\"uextt\" style=\"font-size:{:.1}px\">{}</text>", ex0 + ew / 2.0, y + 28.0, fit(n, ew - 14.0, 13.5), esc(n)));
        } else {
            o.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" class=\"uextt\" style=\"font-size:{:.1}px\">{}</text><text x=\"{:.1}\" y=\"{:.1}\" class=\"uextd\" style=\"font-size:{:.1}px\">{}</text>",
                ex0 + ew / 2.0, y + 19.0, fit(n, ew - 14.0, 13.5), esc(n), ex0 + ew / 2.0, y + 37.0, fit(det, ew - 14.0, 11.5), esc(det)
            ));
        }
        o.push_str("</g>");
        let of = oofs[i];
        tpls.push((
            format!("ext:{i}"),
            format!(
                "{}{}{}",
                super::interact::line(s, &format!("<b>{}</b>", esc(n)), &format!("{n}は、このシステムが使う、外のものです。")),
                super::interact::line(s, &esc(&of.item), ""),
                super::interact::line(s, &format!("<span class=\"dim\">sdh が検査しない理由：{}</span>", esc(&of.reason)), "内容と、sdhが検査しない理由は、画面にあります。")
            ),
        ));
    }
    o.push_str("</svg>");
    super::interact::render(super::interact::Fig {
        layers: vec![
            ("このシステム".into(), super::interact::span(s, &format!("真ん中の箱が <b>{}</b> です。中の色の箱は、コンテキストです。マウスを載せると、そのコンテキストの責務が右に出ます。", esc(&sys)), &format!("真ん中の箱が{}です。中の色の箱が、コンテキストです。", sys))),
            ("使う人".into(), super::interact::span(s, &format!("左の人形が、使う人です。<b>機能 {feats} 件</b>を使います。人形にマウスを載せると、機能の一覧が出ます。"), &format!("左の人形が、使う人です。機能を{feats}件使います。"))),
            ("外で使うもの".into(), super::interact::span(s, &format!("右の点線の箱は、{} が使う<b>外のもの {} 件</b>です。sdh はここを検査しません（検査対象外）。箱にマウスを載せると、何を使い、なぜ検査しないかが出ます。", esc(&sys), exts.len()), &format!("右の点線の箱は、{}が使う、外のもの{}件です。sdhは、ここを検査しません。", sys, exts.len()))),
        ],
        bar: String::new(),
        stage: o,
        hint: String::new(),
        tpls,
        tail: String::new(),
        caption: format!("システム関連図。{} と、使う人と、外で使うもの。図の上のボタンで、表示する範囲を切り替えます。", esc(&sys)),
        attrs: " data-g=\"sys\"".into(),
    })
}

/// ユースケース図。使う人と、システムの枠の中のユースケース（機能仕様）。
/// 層：1 使う人とシステム → 2 機能 → 3 コンテキストの色（楕円を、その機能の要求がいちばん多く関わるコンテキストの色で塗る）。
pub(super) fn use_case(s: &Spec) -> String {
    let mut feats: Vec<_> = s.features.iter().collect();
    if feats.is_empty() {
        return String::new();
    }
    feats.sort_by(|a, b| a.value.id.cmp(&b.value.id));
    let ctxs: Vec<String> = s.context_map.as_ref().map(|d| d.value.contexts.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let n = feats.len();
    let cols = if n > 8 { 2 } else { 1 };
    let rows = n.div_ceil(cols);
    let (ew, eh, gx, gy) = (270.0_f64, 38.0_f64, 24.0_f64, 12.0_f64);
    let bx = 190.0_f64;
    let bw = cols as f64 * ew + (cols as f64 - 1.0) * gx + 40.0;
    let bh = rows as f64 * (eh + gy) + 50.0;
    let w = bx + bw + if cols > 1 { 140.0 } else { 20.0 };
    let h = bh + 30.0;
    let sys = system_name(s);
    let mut tpls: Vec<(String, String)> = vec![];
    let mut o = format!("<svg viewBox=\"0 0 {w:.0} {h:.0}\" class=\"fig uml\" role=\"img\" aria-label=\"ユースケース図\">");
    let ay = 15.0 + bh / 2.0;
    o.push_str(&format!("<g data-l=\"1\"><rect x=\"{bx}\" y=\"15\" width=\"{bw:.1}\" height=\"{bh:.1}\" rx=\"4\" class=\"ubound\"/><text x=\"{:.1}\" y=\"36\" class=\"usyst\">{}</text></g>", bx + bw / 2.0, esc(&sys)));
    o.push_str(&format!("<g data-l=\"1\" data-k=\"actor\">{}</g>", actor_svg(70.0, ay, "利用者")));
    if cols > 1 {
        o.push_str(&format!("<g data-l=\"1\" data-k=\"actor\">{}</g>", actor_svg(bx + bw + 70.0, ay, "利用者")));
    }
    tpls.push(("actor".into(), super::interact::line(s, &format!("<b>利用者</b>：{} の機能 {n} 件を使います（2 列のときは、同じ利用者を右にも描いています）。", esc(&sys)), &format!("利用者は、{sys}の機能を{n}件使います。"))));
    for (i, d) in feats.iter().enumerate() {
        let f = &d.value;
        let (c, r) = (i / rows, i % rows);
        let ex = bx + 20.0 + c as f64 * (ew + gx);
        let ey = 50.0 + r as f64 * (eh + gy);
        let best = ctxs.iter().max_by_key(|cn| f.requirements.iter().filter(|q| q.touches.as_ref().is_some_and(|t| &t.context == *cn)).count()).map(|cn| ctx_color(s, cn)).unwrap_or("#999999");
        let touched: Vec<String> = ctxs.iter().filter(|cn| f.requirements.iter().any(|q| q.touches.as_ref().is_some_and(|t| &t.context == *cn))).map(|cn| format!("ctx:{cn}")).collect();
        let name: String = f.title.split(['（', '(']).next().unwrap_or(&f.title).trim().to_string();
        let line = if c == 0 { format!("<line x1=\"92\" y1=\"{ay:.1}\" x2=\"{ex:.1}\" y2=\"{:.1}\" class=\"uline thin\"/>", ey + eh / 2.0) } else { format!("<line x1=\"{:.1}\" y1=\"{ay:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" class=\"uline thin\"/>", bx + bw + 48.0, ex + ew, ey + eh / 2.0) };
        o.push_str(&format!(
            "<g data-l=\"2\" data-k=\"feat:{} {}\">{line}<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" class=\"ucase ugray\"/><ellipse data-l=\"3\" cx=\"{:.1}\" cy=\"{:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" style=\"fill:{best};fill-opacity:.16;stroke:{best}\" class=\"ucase\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"ucaset\" style=\"font-size:{:.1}px\">{}</text></g>",
            esc(&f.id),
            esc(&touched.join(" ")),
            ex + ew / 2.0, ey + eh / 2.0, ew / 2.0, eh / 2.0,
            ex + ew / 2.0, ey + eh / 2.0, ew / 2.0, eh / 2.0,
            ex + ew / 2.0, ey + eh / 2.0 + 5.0, fit(&name, ew - 30.0, 13.5), esc(&name)
        ));
        tpls.push((format!("feat:{}", f.id), feat_tpl(s, f)));
    }
    o.push_str("</svg>");
    let legend: String = ctxs.iter().map(|c| format!("<span class=\"chip\" style=\"--c:{}\" data-k=\"ctx:{}\">{}</span>", ctx_color(s, c), esc(c), esc(&ctx_title(s, c)))).collect::<Vec<_>>().join(" ");
    for c in &ctxs {
        tpls.push((format!("ctx:{c}"), ctx_tpl(s, c)));
    }
    super::interact::render(super::interact::Fig {
        layers: vec![
            ("使う人".into(), super::interact::span(s, &format!("枠が <b>{}</b>、外の人形が使う人です。", esc(&sys)), &format!("枠が{}で、外の人形が、使う人です。", sys))),
            ("機能".into(), super::interact::span(s, &format!("枠の中の楕円が、使う人の使う<b>機能 {n} 件</b>（機能仕様）です。楕円にマウスを載せると、要求の数と、どのコンテキストに関わるかが出ます。"), &format!("枠の中の楕円が、使う人の使う機能{n}件です。"))),
            ("コンテキストの色".into(), super::interact::span(s, &format!("楕円の色は、その機能の要求が<b>いちばん多く関わるコンテキスト</b>です。下のラベルにマウスを載せると、そのコンテキストに関わる機能だけを強調します：{legend}"), &"楕円の色は、その機能の要求が、いちばん多く関わるコンテキストの色です。".to_string())),
        ],
        bar: String::new(),
        stage: o,
        hint: String::new(),
        tpls,
        tail: String::new(),
        caption: format!("ユースケース図。使う人と、機能仕様 {n} 件。図の上のボタンで、表示する範囲を切り替えます。"),
        attrs: " data-g=\"usecase\"".into(),
    })
}

/// ドメインモデル図。コンテキストごとの枠（パッケージ）に、集約（クラスの箱：名前・状態・決まりの数）と値オブジェクトを並べ、コンテキストどうしの関係を添える。
/// 層：1 コンテキスト → 2 集約 → 3 値オブジェクト → 4 関係と方針。同じ値オブジェクトにマウスを載せると、ほかのコンテキストの同じ値も強調する。
pub(super) fn domain_model(s: &Spec, v: &View) -> String {
    let ms: Vec<_> = s.models.iter().filter(|d| v.files.iter().any(|(p, _)| p == &d.path)).collect();
    if ms.is_empty() {
        return String::new();
    }
    let rels = s.context_map.as_ref().map(|d| d.value.relations.clone()).unwrap_or_default();
    let mut tpls: Vec<(String, String)> = vec![];
    let mut vo_seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut pk = String::new();
    for d in &ms {
        let m = &d.value;
        let col = ctx_color(s, &m.context);
        let classes: String = m
            .aggregates
            .iter()
            .map(|a| {
                let name = super::html::term_of(s, &a.name);
                let states = if a.states.is_empty() { String::new() } else { format!("<div class=\"ucls-r\">状態：{}</div>", esc(&a.states.join(" / "))) };
                let invs: String = a.invariants.iter().take(4).map(|i| format!("<li>{}</li>", esc(&super::head_of(&super::first_sentence(&i.statement), 60)))).collect();
                let more = if a.invariants.len() > 4 { format!("<p class=\"dim\">ほか {} 件</p>", a.invariants.len() - 4) } else { String::new() };
                let ops: Vec<String> = a.commands.iter().map(|c| c.name.clone()).collect();
                tpls.push((
                    format!("agg:{}:{}", m.context, a.name),
                    format!(
                        "{}{}{}{}<ul>{invs}</ul>{more}<p><a href=\"{}\">全文で見る</a></p>",
                        super::interact::line(s, &format!("<b>{name}</b> <span class=\"dim\">{}の集約</span>", esc(&ctx_title(s, &m.context))), &format!("{name}は、{}の集約です。", ctx_title(s, &m.context))),
                        if a.states.is_empty() { String::new() } else { super::interact::line(s, &format!("状態：{}", esc(&a.states.join(" → "))), &format!("状態は{}つです。", a.states.len())) },
                        if ops.is_empty() { String::new() } else { super::interact::line(s, &format!("操作：{}", esc(&ops.join("・"))), &format!("操作は{}種類です。", ops.len())) },
                        super::interact::line(s, &format!("不変条件（いつも守るルール）{} 件：", a.invariants.len()), &if a.invariants.is_empty() { "不変条件はありません。".to_string() } else { format!("不変条件は{}件です。一覧は画面にあります。", a.invariants.len()) }),
                        super::html::detail_href(&v.bundle, "main", &format!("agg-{}-{}", m.context, a.name))
                    ),
                ));
                format!("<div class=\"ucls\" data-k=\"agg:{}:{} ctx:{}\"><div class=\"ucls-h\"><span class=\"st2\">«集約»</span><b>{name}</b></div>{states}<div class=\"ucls-r\">不変条件 {} 件</div></div>", esc(&m.context), esc(&a.name), esc(&m.context), a.invariants.len())
            })
            .collect();
        let vos: String = m
            .value_objects
            .iter()
            .map(|vo| {
                vo_seen.entry(vo.name.clone()).or_default().push(m.context.clone());
                format!("<span class=\"uvo\" data-k=\"vo:{}\">{}</span>", esc(&vo.name), super::html::term_of(s, &vo.name))
            })
            .collect();
        let out_rel: Vec<String> = rels.iter().filter(|r| r.upstream == m.context).map(|r| format!("→ {}（{}）", ctx_title(s, &r.downstream), r.id)).collect();
        tpls.push((format!("ctx:{}", m.context), ctx_tpl(s, &m.context)));
        pk.push_str(&format!(
            "<div class=\"upk\" style=\"--c:{col}\"><div class=\"upk-t\" data-k=\"ctx:{}\">{}<span class=\"dim\"> {}</span></div><div class=\"upk-b\">{}{}<div data-l=\"4\"><div class=\"upk-p\">方針 {} 件</div>{}</div></div></div>",
            esc(&m.context),
            esc(&ctx_title(s, &m.context)),
            esc(&m.context),
            if classes.is_empty() { "<div class=\"dim\" data-l=\"2\">集約なし</div>".to_string() } else { format!("<div class=\"ucls-g\" data-l=\"2\">{classes}</div>") },
            if vos.is_empty() { String::new() } else { format!("<div class=\"uvos\" data-l=\"3\"><span class=\"st2\">«値»</span>{vos}</div>") },
            m.policies.len(),
            if out_rel.is_empty() { String::new() } else { format!("<div class=\"upk-r\">値を渡す先：{}</div>", esc(&out_rel.join("・"))) }
        ));
    }
    for (name, cs) in &vo_seen {
        let convs: String = cs
            .iter()
            .map(|c| {
                let conv = s.models.iter().find(|d| &d.value.context == c).and_then(|d| d.value.value_objects.iter().find(|vo| &vo.name == name)).map(|vo| vo.convention.iter().map(|(k, v)| format!("<span class=\"icode\">{} = {}</span> ", esc(k), esc(v))).collect::<String>()).unwrap_or_default();
                format!("<li>{}：{}</li>", esc(&ctx_title(s, c)), if conv.is_empty() { "規約の書き込みなし".into() } else { conv })
            })
            .collect();
        let by: Vec<String> = rels.iter().filter(|r| r.carries.contains(name)).map(|r| format!("{}（{} → {}）", r.id, ctx_title(s, &r.upstream), ctx_title(s, &r.downstream))).collect();
        tpls.push((
            format!("vo:{name}"),
            {
                let same = cs.iter().map(|c| s.models.iter().find(|d| &d.value.context == c).and_then(|d| d.value.value_objects.iter().find(|vo| &vo.name == name)).map(|vo| vo.convention.clone()).unwrap_or_default()).collect::<std::collections::BTreeSet<_>>().len() <= 1;
                format!(
                    "{}{}<ul>{convs}</ul>{}",
                    super::interact::line(s, &format!("<b>{}</b>", super::html::term_of(s, name)), &format!("{}は、値オブジェクトです。", super::html::term_of(s, name))),
                    super::interact::line(s, &format!("{} つのコンテキストに定義があります（強調したラベルが、同じ値オブジェクト）。", cs.len()), &format!("{}つのコンテキストに定義があり、書き方は{}。", cs.len(), if same { "どれも同じです" } else { "コンテキストによって違います" })),
                    if by.is_empty() { String::new() } else { super::interact::line(s, &format!("この値をやり取りする関係：{}", esc(&by.join("・"))), &format!("この値をやり取りする関係は{}件です。", by.len())) }
                )
            },
        ));
    }
    super::interact::render(super::interact::Fig {
        layers: vec![
            ("コンテキスト".into(), super::interact::span(s, &format!("色の枠が、コンテキスト <b>{} つ</b>です。コンテキストの名前にマウスを載せると、その責務が右に出ます。", ms.len()), &format!("色の枠が、コンテキスト{}つです。", ms.len()))),
            ("集約".into(), super::interact::span(s, "白い箱が<b>集約</b>（一緒に整合性を守るまとまり）です。箱にマウスを載せると、状態と、いつも守るルール（不変条件）が出ます。", &"白い箱が集約です。集約は、一緒に更新しないと不変条件を満たさなくなるデータと処理を、1つにまとめた単位です。".to_string())),
            ("値オブジェクト".into(), super::interact::span(s, "小さなラベルが<b>値オブジェクト</b>です。ラベルにマウスを載せると、<b>ほかのコンテキストにある同じ値</b>も強調し、コンテキストごとの書き方（規約）が出ます。", &"小さなラベルが、値オブジェクトです。同じ値オブジェクトが、ほかのコンテキストにもあれば、マウスを載せたときに一緒に強調します。".to_string())),
            ("関係と方針".into(), super::interact::span(s, "コンテキストごとの<b>方針</b>（手順のルール）の数と、<b>値を渡す先</b>です。", &"コンテキストごとの方針の数と、値を渡す先です。".to_string())),
        ],
        bar: String::new(),
        stage: format!("<div class=\"upks\">{pk}</div>"),
        hint: String::new(),
        tpls,
        tail: String::new(),
        caption: "ドメインモデル図。図の上のボタンで、表示する範囲を切り替えます。".into(),
        attrs: " data-g=\"domain\"".into(),
    })
}

/// オブジェクト図。流れが運ぶ 1 つの値が、コンテキストを渡るたびに、どの規約（convention）の姿になるかを、実体の箱で並べる。
/// 「▶ 再生」で、箱を順に光らせる（つまみで行き来できる）。
pub(super) fn object_diagram(s: &Spec, fl: &crate::spec::Flow) -> String {
    let conv_of = |ctx: &str| -> Option<BTreeMap<String, String>> { s.models.iter().find(|d| d.value.context == ctx).and_then(|d| d.value.value_objects.iter().find(|vo| vo.name == fl.carries)).map(|vo| vo.convention.clone()) };
    let mut boxes: Vec<(String, String, String, String)> = vec![];
    let mut last = String::new();
    for st in &fl.steps {
        if st.context == last {
            continue;
        }
        last = st.context.clone();
        let col = ctx_color(s, &st.context);
        let attrs: String = match conv_of(&st.context) {
            Some(c) if !c.is_empty() => c.iter().map(|(k, v)| format!("<div>{} = {}</div>", esc(k), esc(v))).collect(),
            _ => "<div class=\"dim\">（規約の書き込みなし）</div>".into(),
        };
        boxes.push((st.via.clone(), st.context.clone(), attrs, col.to_string()));
    }
    if boxes.len() < 2 {
        return String::new();
    }
    let same = boxes.iter().all(|x| x.2 == boxes[0].2);
    let mut row = String::new();
    let mut tpls = vec![];
    let m = boxes.len();
    for (i, (via, ctx, attrs, col)) in boxes.iter().enumerate() {
        if i > 0 {
            row.push_str(&format!("<span class=\"uobj-ar\" data-seq=\"{i}\"><small>{}</small>→</span>", esc(via)));
        }
        row.push_str(&format!("<div class=\"uobj\" style=\"--c:{col}\" data-seq=\"{i}\"><div class=\"uobj-h\"><u>{}での書き方</u></div><div class=\"uobj-a\">{attrs}</div></div>", esc(&ctx_title(s, ctx))));
        let from = if i > 0 { super::interact::line(s, &format!("{} から、関係 {} で受け取りました。", esc(&ctx_title(s, &boxes[i - 1].1)), esc(via)), &format!("{}から受け取りました。", ctx_title(s, &boxes[i - 1].1))) } else { super::interact::line(s, "ここから始まります。", "") };
        let changed = i > 0 && boxes[i - 1].2 != *attrs;
        tpls.push((
            format!("seq:{i}"),
            format!(
                "<div class=\"ist\">{} / {m}</div>{}{from}<div class=\"uobj-a\">{attrs}</div>{}",
                i + 1,
                super::interact::line(s, &format!("<b>{}での書き方</b>", esc(&ctx_title(s, ctx))), &format!("手順{}。{}です。", i + 1, ctx_title(s, ctx))),
                if i == 0 { String::new() } else if changed { super::interact::line(s, "前のコンテキストと書き方が<b>違います</b>（変換）。", "前のコンテキストと、書き方が違います。") } else { super::interact::line(s, "前のコンテキストと同じ書き方です。", "書き方は、前のコンテキストと同じです。") }
            ),
        ));
    }
    super::interact::render(super::interact::Fig {
        layers: vec![],
        bar: format!("<span class=\"iseq-ui\"><button type=\"button\" class=\"iseq-p\">▶ 再生</button><input type=\"range\" class=\"iseq-r\" min=\"0\" max=\"{}\" value=\"0\" aria-label=\"手順\"></span>", m - 1),
        stage: format!("<div class=\"uobjs\">{row}</div>"),
        hint: format!("「▶ 再生」を押すと、値「{}」がコンテキストを順に渡り、コンテキストごとの書き方を強調します。つまみを動かすと、1 手順ずつ前後に移れます。", super::html::term_of(s, &fl.carries)),
        tpls,
        tail: String::new(),
        caption: format!(
            "オブジェクト図（流れ {}：{}）。流れがやり取りする値「{}」の 1 つの実体を、受け取るコンテキストごとに、そのコンテキストの規約（属性 = 値）で書いたものです。矢印の上は、やり取りに使う関係です。{}",
            esc(&fl.id),
            esc(&fl.title),
            super::html::term_of(s, &fl.carries),
            if same { "この流れでは、どのコンテキストでも同じ書き方です（書き方を変える変換が無い）。" } else { "" }
        ),
        attrs: " data-g=\"object\"".into(),
    })
}
