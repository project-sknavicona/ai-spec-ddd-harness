//! 要点：最初の画面で、決めることの数と、どれから見るかが分かるようにする。

use super::question::{ATTENTIONS, Attention};
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::labels::{bundle_title, usual_signoff};
use crate::verdict::domain::decision_point::DecisionPoint;

/// 要点の囲みと、早見表。
pub fn key_points(given: &Materials, stage: &StageMaterial) -> String {
    let signoff = usual_signoff(stage.name.stage());
    let how = signoff.text();
    let points = &stage.points;
    let mut html = String::from("<div class=\"bluf\">");
    html.push_str(&match points.len() {
        0 => format!("<p class=\"bluf-main\">この{how}で決めることはありません。</p>"),
        count => format!("<p class=\"bluf-main\">この{how}で決めることは <b>{count} 件</b>です。</p>"),
    });
    let counts: Vec<String> = ATTENTIONS.iter().filter_map(|attention| count_of(stage, *attention)).collect();
    if !counts.is_empty() {
        html.push_str(&format!("<p class=\"bluf-cats\">{}</p>", counts.join("　")));
    }
    if points.iter().any(|point| Attention::of(point) == Attention::Watch) {
        html.push_str("<p class=\"bluf-sub\">⚠ の項目は、規則が「直しが要りそう」な所を見つけたものです。先に読みます。</p>");
    }
    html.push_str(&format!(
        "<p class=\"bluf-rec\">決めたら：よければ端末で <code>sdh {} {}</code> を打って記録（AI のセッションの中では打てません）。直してほしいときは、決めることの番号を添えて書いた人へ。</p>",
        signoff.command(),
        esc(&stage.name.to_string())
    ));
    let unconfirmed: Vec<String> = given.unconfirmed_before(&stage.name).iter().map(bundle_title).collect();
    if !unconfirmed.is_empty() {
        html.push_str(&format!(
            "<p class=\"bluf-block\">【待ち】今はまだ記録できません。先に {} が有効になる必要があります。要判断事項の一覧は今から読めます。</p>",
            unconfirmed.join("、")
        ));
    }
    html + "</div>" + &glance(stage)
}

/// 分類 1 つの件数と、項目へのリンク。
fn count_of(stage: &StageMaterial, attention: Attention) -> Option<String> {
    let numbered = stage.points.iter().enumerate().filter(|(_, point)| Attention::of(point) == attention);
    let links: Vec<String> = numbered.map(|(i, _)| format!("<a href=\"#q-{0}\">{0}</a>", i + 1)).collect();
    let lead = if attention == Attention::Watch { "決めること " } else { "" };
    (!links.is_empty()).then(|| format!("{} {} 件（{lead}{}）", attention.badge(), links.len(), links.join("・")))
}

/// 決めることの早見表。分類の順に並べ、番号は変えない。
fn glance(stage: &StageMaterial) -> String {
    if stage.points.is_empty() {
        return String::new();
    }
    let mut numbered: Vec<_> = stage.points.iter().enumerate().map(|(i, point)| (Attention::of(point), i + 1, point)).collect();
    numbered.sort_by_key(|(attention, n, _)| (*attention, *n));
    let row = |(attention, n, point): &(Attention, usize, &DecisionPoint)| {
        let title = point.title.replace('`', "");
        let first = title.split('。').next().unwrap_or("");
        format!("<li><a href=\"#q-{n}\"><b class=\"qn\">{n}</b>{}<span class=\"qt\">{}</span></a></li>", attention.badge(), esc(first))
    };
    let rows: String = numbered.iter().map(row).collect();
    format!("<div class=\"glance\"><div class=\"glance-h\">決めることの早見表（押すと、その項目へ）</div><ol class=\"glance-l\">{rows}</ol></div>")
}
