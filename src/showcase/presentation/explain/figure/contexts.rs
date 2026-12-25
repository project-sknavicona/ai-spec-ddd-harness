//! コンテキストを輪に並べ、関係を値を渡す向きの矢印で結ぶ図。両方向の関係は、赤の破線で目立たせる。

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use super::MovingFigure;
use super::explained::{context_note, relation_note};
use super::flows::flow_json;
use super::spoken::span;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::{color_at, is_two_way};
use crate::showcase::presentation::explain::escape::{esc, fit, head_of, json_str};
use crate::specification::domain::context_map::{Context, Relation};

type Point = (f64, f64);

/// コンテキストの箱の幅と高さ。
const BOX: (f64, f64) = (178.0, 58.0);
/// 関係の脇の文字の高さ。
const LABEL_HEIGHT: f64 = 14.0;

/// 概要の図。
pub fn context_figure(given: &Materials) -> String {
    ContextFigure::new(given, false).map_or_else(String::new, |figure| figure.html())
}

/// 全文の図。矢印の脇に関係の ID も書き、下の表と行き来しなくてよいようにする。
pub fn relation_figure(given: &Materials) -> String {
    ContextFigure::new(given, true).map_or_else(String::new, |figure| figure.html())
}

struct ContextFigure<'a> {
    given: &'a Materials,
    contexts: &'a [Context],
    relations: &'a [Relation],
    /// 関係の ID も書くか
    with_ids: bool,
    width: f64,
    /// 箱の中心
    centers: Vec<Point>,
}

/// 置いた文字の中心と幅。
struct PlacedLabel {
    center: Point,
    width: f64,
}

/// 箱の縁の点。center から向き (dx, dy) に出た所で、矢印の先が箱に掛からないように少し離す。
fn edge_point((x, y): Point, (dx, dy): Point) -> Point {
    let reach = |half: f64, d: f64| if d.abs() < 1e-9 { f64::INFINITY } else { (half + 4.0) / d.abs() };
    let t = reach(BOX.0 / 2.0, dx).min(reach(BOX.1 / 2.0, dy));
    (x + dx * t, y + dy * t)
}

fn text_width(text: &str) -> f64 {
    text.chars().map(|c| if c.is_ascii() { 7.0 } else { 12.5 }).sum()
}

impl<'a> ContextFigure<'a> {
    fn new(given: &'a Materials, with_ids: bool) -> Option<ContextFigure<'a>> {
        let map = &given.spec.context_map.as_ref()?.value;
        let n = map.contexts.len();
        if n == 0 {
            return None;
        }
        // ID を書く図は、箱どうしを離す
        let (width, height, radius) = match (n <= 2, with_ids) {
            (true, true) => (900.0, 200.0, (200.0, 0.0)),
            (true, false) => (720.0, 200.0, (200.0, 0.0)),
            (false, true) => (900.0, 460.0, (320.0, 170.0)),
            (false, false) => (720.0, 380.0, (240.0, 130.0)),
        };
        let (cx, cy) = (width / 2.0, height / 2.0);
        let center = |i: usize| {
            if n <= 2 {
                return (cx + if i == 0 { -radius.0 } else { radius.0 }, cy);
            }
            let angle = -FRAC_PI_2 + TAU * i as f64 / n as f64 + if n == 4 { FRAC_PI_4 } else { 0.0 };
            (cx + radius.0 * angle.cos(), cy + radius.1 * angle.sin())
        };
        Some(ContextFigure { given, contexts: &map.contexts, relations: &map.relations, with_ids, width, centers: (0..n).map(center).collect() })
    }

    fn center_of(&self, context: &str) -> Option<Point> {
        self.contexts.iter().position(|c| c.name == context).map(|i| self.centers[i])
    }

    fn html(&self) -> String {
        let mut notes = vec![];
        let (arrows, labels) = self.arrows(&mut notes);
        let boxes = self.boxes(&mut notes);
        // 上下の余白を残さないように、高さを箱の位置に合わせる
        let ys = || self.centers.iter().map(|center| center.1);
        let top = ys().fold(f64::INFINITY, f64::min) - BOX.1 / 2.0 - 30.0;
        let bottom = ys().fold(f64::NEG_INFINITY, f64::max) + BOX.1 / 2.0 + 30.0;
        let (contexts, relations) = (self.contexts.len(), self.relations.len());
        let stage = format!(
            "<svg viewBox=\"0 {top:.1} {} {:.1}\" class=\"fig pmap\" role=\"img\" aria-label=\"コンテキスト {contexts} つと関係 {relations} 件の図。矢印は値を渡す向き\"><defs>\
<marker id=\"pa\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"pah\"/></marker>\
<marker id=\"pw\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"pwh\"/></marker></defs>{arrows}{boxes}{labels}</svg>",
            self.width,
            bottom - top
        );
        let mut figure = MovingFigure {
            layers: self.layers(),
            stage,
            notes,
            caption: format!("コンテキスト {contexts} つと、コンテキストどうしの関係 {relations} 件。図の上のボタンで、表示する範囲を切り替えます。"),
            ..MovingFigure::default()
        };
        if !self.given.spec.flows.is_empty() {
            self.add_flows(&mut figure);
        }
        figure.attrs.push_str(" data-g=\"ctx\"");
        figure.html()
    }

    /// 矢印と、脇の文字。
    fn arrows(&self, notes: &mut Vec<(String, String)>) -> (String, String) {
        let (mut arrows, mut labels) = (String::new(), String::new());
        let mut placed: Vec<PlacedLabel> = vec![];
        for r in self.relations.iter().filter(|r| r.upstream != r.downstream) {
            let (Some(from), Some(to)) = (self.center_of(&r.upstream), self.center_of(&r.downstream)) else { continue };
            let both = is_two_way(self.relations, r);
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let length = (dx * dx + dy * dy).sqrt().max(1.0);
            let (ux, uy) = (dx / length, dy / length);
            // 両方向の 2 本は、少しずらして並べる
            let shift = if both { 9.0 } else { 0.0 };
            let shifted = |(x, y): Point| (x + -uy * shift, y + ux * shift);
            let (start, end) = (shifted(edge_point(from, (ux, uy))), shifted(edge_point(to, (-ux, -uy))));
            let (class, marker, layer, warned) = if both { (" warn", "pw", 3, " data-warn=\"1\"") } else { ("", "pa", 2, "") };
            let keys = esc(&format!("rel:{} ctx:{} ctx:{}", r.id, r.upstream, r.downstream));
            arrows.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" class=\"pe{class}\" marker-end=\"url(#{marker})\" data-l=\"{layer}\" data-k=\"{keys}\"{warned}/>",
                start.0, start.1, end.0, end.1
            ));
            notes.push((format!("rel:{}", r.id), relation_note(self.given, r, both)));
            let count = format!("値 {} 個", r.carries.len());
            let (text, width) = if self.with_ids {
                (format!("{}（{count}）", esc(&r.id)), text_width(&r.id) + text_width(&count) + 25.0)
            } else {
                (count.clone(), text_width(&count))
            };
            let center = place_label(&placed, start, end, (-uy, ux), width);
            placed.push(PlacedLabel { center, width });
            labels.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" class=\"plbl{class}\" data-l=\"{layer}\" data-k=\"{keys}\"{warned}>{text}</text>", center.0, center.1 + 4.5));
        }
        (arrows, labels)
    }

    fn boxes(&self, notes: &mut Vec<(String, String)>) -> String {
        let mut boxes = String::new();
        let (width, height) = BOX;
        for (i, context) in self.contexts.iter().enumerate() {
            let (x, y) = self.centers[i];
            let (left, top, middle) = (x - width / 2.0, y - height / 2.0, x + 4.0);
            let color = color_at(i);
            let name = esc(&context.name);
            let title = if context.title.is_empty() { &context.name } else { &context.title };
            notes.push((format!("ctx:{}", context.name), context_note(self.given, &context.name)));
            boxes.push_str(&format!(
                "<g data-l=\"1\" data-k=\"ctx:{name}\"><rect x=\"{left:.1}\" y=\"{top:.1}\" width=\"{width}\" height=\"{height}\" rx=\"10\" class=\"pnode\" style=\"stroke:{color}\"/><rect x=\"{left:.1}\" y=\"{top:.1}\" width=\"8\" height=\"{height}\" rx=\"4\" style=\"fill:{color}\"/>\
<text x=\"{middle:.1}\" y=\"{:.1}\" class=\"pnt\" style=\"font-size:{:.1}px\">{}</text><text x=\"{middle:.1}\" y=\"{:.1}\" class=\"pnn\">{name}</text></g>",
                y - 3.0,
                fit(title, width - 24.0, 17.0),
                esc(title),
                y + 17.0
            ));
        }
        boxes
    }

    fn layers(&self) -> Vec<(String, String)> {
        let given = self.given;
        let contexts = self.contexts.len();
        let two_way = self.relations.iter().filter(|r| is_two_way(self.relations, r)).count();
        let (one_way, pairs) = (self.relations.len() - two_way, two_way / 2);
        let beside = if self.with_ids { "文字は関係の ID と、" } else { "数" };
        let mut layers = vec![
            (
                "コンテキスト".to_string(),
                span(
                    given,
                    &format!("業務を <b>{contexts} つのコンテキスト</b>に分けています。コンテキストごとに、用語と規則を持ちます。箱にマウスを載せると、そのコンテキストの責務が右に出ます。"),
                    &format!("業務を{contexts}つのコンテキストに分けています。コンテキストごとに、使う用語と規則を決めています。"),
                ),
            ),
            (
                "関係の向き".to_string(),
                span(
                    given,
                    &format!("コンテキストどうしは、<b>矢印の向きにだけ</b>値を渡します（片方向の関係 {one_way} 件）。脇の{beside}は渡す値の数です。矢印にマウスを載せると、何を渡すかが出ます。"),
                    &format!("コンテキストのあいだでは、矢印の向きにだけ値を渡します。片方向の関係は{one_way}件です。"),
                ),
            ),
        ];
        if pairs > 0 {
            let shown = format!(
                "<span class=\"lg warn\">⇄ 赤の破線</span>は両方向の関係（{pairs} 組）。両方向の関係にした 2 つのコンテキストは、互いのコードを参照してよいことになり、sdh コマンドは、その参照を境界の違反（CONTEXT-BOUNDARY）として報告しません。要求を送る向きと結果を返す向きを別の関係として数えるので、要求と結果をやり取りする 2 つのコンテキストは両方向になります。"
            );
            let say = "赤い破線は、両方向の関係です。両方向にした2つのコンテキストは、互いのコードを参照してよく、sdhコマンドは、その参照を違反として報告しません。";
            layers.push(("両方向の関係".to_string(), span(given, &shown, say)));
        }
        layers
    }

    /// 流れの再生を足す。
    fn add_flows(&self, figure: &mut MovingFigure) {
        let flows = &self.given.spec.flows;
        figure.layers.push((
            "流れを再生".to_string(),
            span(
                self.given,
                "値がコンテキストからコンテキストへ<b>やり取りされる順番</b>を、マーカーの移動と音で示します。流れを選んで「▶ 再生」を押してください。つまみを動かすと、1 手順ずつ前後に移れます。",
                "流れを選んで再生を押すと、値をやり取りする順番を、マーカーの移動で示します。",
            ),
        ));
        let layer = figure.layers.len();
        let choices: String = flows.iter().map(|d| format!("<option value=\"{0}\">{0} {1}</option>", esc(&d.value.id), esc(&head_of(&d.value.title, 24)))).collect();
        figure.bar = format!("<span class=\"iflow-ui\" data-l=\"{layer}\" data-only><select class=\"iflow-sel\" aria-label=\"流れを選ぶ\">{choices}</select><button type=\"button\" class=\"iflow-p\">▶ 再生</button><input type=\"range\" class=\"iflow-r\" min=\"0\" max=\"1\" value=\"0\" aria-label=\"流れの手順\"></span>");
        let centers: Vec<String> = self.contexts.iter().zip(&self.centers).map(|(c, (x, y))| format!("{}:[{x:.1},{y:.1}]", json_str(&c.name))).collect();
        let steps: Vec<String> = flows.iter().map(|d| flow_json(self.given, &d.value)).collect();
        figure.tail = format!("<script type=\"application/json\" class=\"iflows\">{{\"pos\":{{{}}},\"flows\":[{}]}}</script>", centers.join(","), steps.join(","));
        figure.attrs = format!(" data-flow-layer=\"{layer}\"");
    }
}

/// 矢印の脇の、文字の中心。線に掛からないように normal の側へ離し、置いた文字と重ならない所を選ぶ。
fn place_label(placed: &[PlacedLabel], start: Point, end: Point, normal: Point, width: f64) -> Point {
    let reach = 6.0 + (normal.0.abs() * width / 2.0) + (normal.1.abs() * LABEL_HEIGHT / 2.0);
    let at = |t: f64| (start.0 + (end.0 - start.0) * t + normal.0 * reach, start.1 + (end.1 - start.1) * t + normal.1 * reach);
    let is_free = |(x, y): &Point| {
        placed.iter().all(|label| (x - label.center.0).abs() > (width + label.width) / 2.0 + 6.0 || (y - label.center.1).abs() > LABEL_HEIGHT + 4.0)
    };
    [0.5, 0.32, 0.68, 0.22, 0.78].into_iter().map(at).find(is_free).unwrap_or_else(|| at(0.5))
}
