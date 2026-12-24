//! 集約の状態の図。操作のボタンを押すと、状態の変化を見せる。

use super::MovingFigure;
use super::spoken::say_json;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::{esc, fit, json_str};
use crate::specification::domain::model::Aggregate;

const BOX_WIDTH: f64 = 130.0;
const BOX_HEIGHT: f64 = 40.0;
const GAP: f64 = 70.0;
/// 矢印 1 本ごとに足す高さ。
const LANE: f64 = 26.0;

/// 操作による、状態の変化。
struct Transition<'a> {
    command: &'a str,
    /// 変わる前の状態の番号。作る操作なら None
    from: Option<usize>,
    to: usize,
}

fn transitions(aggregate: &Aggregate) -> Vec<Transition<'_>> {
    let index = |state: &String| aggregate.states.iter().position(|known| known == state);
    let mut found = vec![];
    for command in aggregate.commands.iter().filter(|c| !c.to.is_empty()) {
        let Some(to) = index(&command.to) else { continue };
        if command.from.is_empty() {
            found.push(Transition { command: &command.name, from: None, to });
        }
        found.extend(command.from.iter().filter_map(index).map(|from| Transition { command: &command.name, from: Some(from), to }));
    }
    found
}

/// 状態の箱の左端。
fn left_of(state: usize) -> f64 {
    40.0 + state as f64 * (BOX_WIDTH + GAP)
}

fn center_of(state: usize) -> f64 {
    left_of(state) + BOX_WIDTH / 2.0
}

/// 集約の状態の図。終端の状態は、二重の枠にする。
pub fn state_figure(given: &Materials, aggregate: &Aggregate) -> String {
    let moves = transitions(aggregate);
    let count = aggregate.states.len() as f64;
    let lanes = moves.len().max(1) as f64;
    let width = 40.0 + count * BOX_WIDTH + (count - 1.0) * GAP + 40.0;
    let top = 30.0 + LANE * lanes;
    let height = top + BOX_HEIGHT + 20.0 + LANE * lanes;
    let mut svg = format!(
        "<svg viewBox=\"0 0 {width} {height}\" class=\"fig\" style=\"max-width:calc({width}px * 1.25)\" role=\"img\" aria-label=\"状態の移り変わり\"><defs><marker id=\"as\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>"
    );
    for (k, transition) in moves.iter().enumerate() {
        svg.push_str(&arrow(k, transition, top));
    }
    for (i, state) in aggregate.states.iter().enumerate() {
        let x = left_of(i);
        let inner = if aggregate.terminal.contains(state) {
            format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"16\" class=\"ctx\"/>", x + 4.0, top + 4.0, BOX_WIDTH - 8.0, BOX_HEIGHT - 8.0)
        } else {
            String::new()
        };
        svg.push_str(&format!(
            "<g data-st=\"{0}\"><rect x=\"{x}\" y=\"{top}\" width=\"{BOX_WIDTH}\" height=\"{BOX_HEIGHT}\" rx=\"20\" class=\"ctx\"/>{inner}<text x=\"{1}\" y=\"{2}\" class=\"tc\" style=\"font-size:{3:.1}px\">{0}</text></g>",
            esc(state),
            center_of(i),
            top + BOX_HEIGHT / 2.0 + 5.0,
            fit(state, BOX_WIDTH - 16.0, 14.0)
        ));
    }
    svg.push_str("</svg>");
    MovingFigure {
        stage: svg,
        tail: motion_data(given, aggregate, &moves, top),
        caption: "状態の移り変わり。矢印は操作で、二重の枠は終端の状態（そこから先へは移らない）。右の枠の操作のボタンを押すと、その操作を実行したときの状態の変化を、マーカーの移動で示します。".into(),
        attrs: " data-g=\"state\"".into(),
        ..MovingFigure::default()
    }
    .html()
}

fn arrow(k: usize, transition: &Transition, top: f64) -> String {
    let command = esc(transition.command);
    let to = center_of(transition.to);
    let Some(from) = transition.from else {
        // 作る操作は、左上から入る
        let x = to - 40.0;
        return format!("<path data-mv=\"{k}\" d=\"M{x:.1},12.0 L{to:.1},{top:.1}\" fill=\"none\" class=\"edge\" marker-end=\"url(#as)\"/><text x=\"{x:.1}\" y=\"10.0\" class=\"el\">{command}</text>");
    };
    // 右へ進む遷移は上を、左へ戻る遷移と同じ状態への遷移は下を通す
    let rise = 22.0 + LANE * k as f64;
    let (y, lift) = if transition.to > from { (top, -rise) } else { (top + BOX_HEIGHT, rise) };
    let start = center_of(from);
    let (x0, x1) = if transition.to == from { (start - 20.0, start + 20.0) } else { (start, to) };
    let bend = y + lift;
    format!(
        "<path data-mv=\"{k}\" d=\"M{x0:.1},{y:.1} C{x0:.1},{bend:.1} {x1:.1},{bend:.1} {x1:.1},{y:.1}\" fill=\"none\" class=\"edge\" marker-end=\"url(#as)\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"el\">{command}</text>",
        (x0 + x1) / 2.0,
        y + lift * 0.75 - 3.0
    )
}

/// 図を動かすデータ：状態の位置、操作、始まりの状態、終端の状態。
fn motion_data(given: &Materials, aggregate: &Aggregate, moves: &[Transition], top: f64) -> String {
    let states = &aggregate.states;
    let quoted = |names: &[String]| names.iter().map(|name| json_str(name)).collect::<Vec<_>>().join(",");
    let places: Vec<String> = states.iter().enumerate().map(|(i, state)| format!("{}:[{:.1},{:.1}]", json_str(state), center_of(i), top - 12.0)).collect();
    let moved = |(k, transition): (usize, &Transition)| {
        let (from, to) = (&states[transition.from?], &states[transition.to]);
        let end = if aggregate.terminal.contains(to) { "これは終端の状態で、ここから先へは移りません。" } else { "" };
        let say = say_json(given, &format!("{}を実行しました。状態は、{to}になりました。{end}", transition.command));
        Some(format!("[{},{},{},{k},{say}]", json_str(from), json_str(to), json_str(transition.command)))
    };
    let moved: Vec<String> = moves.iter().enumerate().filter_map(moved).collect();
    let start = moves.iter().find(|transition| transition.from.is_none()).map_or(0, |transition| transition.to);
    format!(
        "<script type=\"application/json\" class=\"istate\">{{\"pos\":{{{}}},\"moves\":[{}],\"start\":{},\"term\":[{}],\"states\":[{}]}}</script>",
        places.join(","),
        moved.join(","),
        json_str(states.get(start).map_or("", String::as_str)),
        quoted(&aggregate.terminal),
        quoted(states)
    )
}
