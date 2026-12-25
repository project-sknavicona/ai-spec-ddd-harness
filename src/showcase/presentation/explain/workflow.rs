//! 作業の流れの図：依頼から、5 つの工程と確認を経て、取り込みまで。いまの位置を強調する。

use super::escape::esc;
use super::index::IndexRow;
use super::labels::{signoff_tag, usual_signoff};
use super::parts::overview_href;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

/// 図に並べる工程の、番号付きの名前と、すること。
const STAGES: [(Stage, &str, &str); 5] = [
    (Stage::Field, "① 検査範囲", "何を検査するかを決める"),
    (Stage::Strategy, "② 戦略設計", "コンテキストと関係を決める"),
    (Stage::Model, "③ 戦術設計", "コンテキストごとの規則を決める"),
    (Stage::Feature, "④ 機能仕様", "要求と合格の条件を書く"),
    (Stage::Verify, "⑤ 実装と検証", "コードを書いてテストする"),
];

/// 図の中の、工程 1 つ。
struct Step<'a> {
    stage: Stage,
    title: &'static str,
    about: &'static str,
    signoff: SignoffKind,
    /// 確認の状態。工程成果物をまだ書いていなければ None
    status: Option<SignoffStatus>,
    next: &'a str,
}

/// いまの位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Position {
    /// 工程の中身を作っている（値は工程の番号）
    Making(usize),
    /// 工程の審査・承認を待っている
    Confirming(usize),
    /// 変更要求の承認を待っている
    ConfirmingChange,
    /// 5 つの工程の確認が済んだ
    Releasing,
}

fn steps(rows: &[IndexRow]) -> [Step<'_>; 5] {
    STAGES.map(|(stage, title, about)| {
        let row = rows.iter().find(|row| row.bundle.stage() == stage);
        Step {
            stage,
            title,
            about,
            signoff: row.map_or_else(|| usual_signoff(stage), |row| row.signoff),
            status: row.map(|row| row.status),
            next: row.map_or("", |row| &row.next),
        }
    })
}

fn position(steps: &[Step], unconfirmed_changes: usize, tested: bool) -> Position {
    for (i, step) in steps.iter().enumerate() {
        match step.status {
            None => return Position::Making(i),
            Some(SignoffStatus::Valid) => {}
            // 今のコードのテストの記録が無ければ、まだ確認に進めない
            Some(_) if step.stage == Stage::Verify && !tested => return Position::Making(i),
            Some(_) => return Position::Confirming(i),
        }
    }
    if unconfirmed_changes > 0 { Position::ConfirmingChange } else { Position::Releasing }
}

/// 流れの図。tested は、今のコミットのテストの受領証があるか。
pub fn workflow_figure(rows: &[IndexRow], tested: bool) -> String {
    let steps = steps(rows);
    let changes = rows.iter().filter(|row| row.bundle.stage() == Stage::Change && row.status != SignoffStatus::Valid).count();
    let now = position(&steps, changes, tested);
    let (place, next) = place_and_next(now, &steps, changes);
    let tag = match now {
        Position::Confirming(i) => signoff_tag(steps[i].signoff, steps[i].status.unwrap_or(SignoffStatus::Missing)),
        _ => String::new(),
    };
    let more = if changes > 0 && now != Position::ConfirmingChange {
        format!("ほかに、承認していない変更要求が {changes} 件あります。")
    } else {
        String::new()
    };
    format!(
        "<figure class=\"pfig wflow\"><p class=\"wfnow\"><b>いまここ</b> <span class=\"wfpl\">{}</span> {tag}<br><span class=\"wfnx\">次にすること：{} {}</span></p><div class=\"scroll\">{}</div><figcaption>作業の流れです。橙の太い枠が、いまの位置です。角の丸い箱が、人が確認するところです。前の工程が、後の工程の前提です。前の工程が変わると、後の工程の審査・承認は失効して、確認し直しになります。①〜⑤の箱を押すと、その工程の概要が開きます。</figcaption></figure>",
        esc(&place),
        esc(&next),
        esc(&more),
        flow_svg(&steps, changes, now)
    )
}

/// いまの位置の説明と、次にすること。
fn place_and_next(now: Position, steps: &[Step], changes: usize) -> (String, String) {
    match now {
        Position::Making(i) if steps[i].status.is_some() => (
            format!("{} を進めているところ", steps[i].title),
            "今のコードのテストの記録（受領証）がまだありません。sdh attest でテストを実行して、記録を残します。".into(),
        ),
        Position::Making(i) => (format!("{} を書いているところ", steps[i].title), format!("{}。", steps[i].about)),
        Position::Confirming(i) => (
            format!("{} の{}を待っているところ", steps[i].title, steps[i].signoff.text()),
            format!("{}。", steps[i].next.replace("右の「決めること」", "下の表の「人が決めること」")),
        ),
        Position::ConfirmingChange => ("変更要求の承認を待っているところ".into(), format!("{changes} 件の変更要求を承認します。")),
        Position::Releasing => (
            "5 つの工程の確認が済んだところ".into(),
            "オーソライザー（取り込みを許可する人）が、本番への取り込みを許可します。許可とデモが済んだかは、仕様からは分からないので、この図には出ません。".into(),
        ),
    }
}

/// 工程の箱の幅と、箱の間。
const STEP_WIDTH: f64 = 190.0;
const STEP_GAP: f64 = 54.0;
/// 依頼の受け付けや取り込みの箱の高さ。
const NODE_HEIGHT: f64 = 44.0;

/// 工程の箱の左端。
fn step_left(i: usize) -> f64 {
    20.0 + i as f64 * (STEP_WIDTH + STEP_GAP)
}

/// 箱の外形。
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Plain,
    /// 始まりと終わり
    End,
    /// 分かれ道
    Question,
    /// いまの位置
    Now,
}

/// 箱 1 つ。(x, y) は左上。
fn node((x, y): (f64, f64), width: f64, shape: Shape, lines: &[&str]) -> String {
    let middle = y + NODE_HEIGHT / 2.0;
    let outline = match shape {
        Shape::Question => format!(
            "<polygon points=\"{},{y} {},{y} {},{middle} {},{} {},{} {x},{middle}\" class=\"wfn q\"/>",
            x + 12.0,
            x + width - 12.0,
            x + width,
            x + width - 12.0,
            y + NODE_HEIGHT,
            x + 12.0,
            y + NODE_HEIGHT
        ),
        _ => {
            let (radius, class) = match shape {
                Shape::End => (22, "end"),
                Shape::Now => (6, "now"),
                _ => (6, ""),
            };
            format!("<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{NODE_HEIGHT}\" rx=\"{radius}\" class=\"wfn {class}\"/>")
        }
    };
    let top = middle + 5.0 - (lines.len() as f64 - 1.0) * 8.0;
    let line = |(i, line): (usize, &&str)| format!("<text x=\"{}\" y=\"{}\" class=\"wft\">{}</text>", x + width / 2.0, top + i as f64 * 16.0, esc(line));
    format!("<g>{outline}{}</g>", lines.iter().enumerate().map(line).collect::<String>())
}

fn arrow(points: &str) -> String {
    format!("<polyline points=\"{points}\" class=\"wfe\" marker-end=\"url(#wfa)\"/>")
}

/// 依頼の受け付けと切り分けの矢印。
const REQUEST_ARROWS: [&str; 11] = [
    "190,42 212,42",
    "382,42 402,42",
    "592,42 638,42",
    "790,42 878,42",
    "973,64 973,108",
    "1070,132 1106,132",
    "1166,110 1166,66",
    "880,132 712,132",
    "497,64 497,92 115,92 115,228",
    "775,64 775,204 832,204 832,228",
    "635,154 635,180 862,180 862,228",
];
/// 取り込みとお披露目の矢印。
const RELEASE_ARROWS: [&str; 6] =
    ["1091,370 1091,408", "996,432 944,432", "752,432 700,432", "508,432 456,432", "264,432 212,432", "1091,454 1091,484 603,484 603,456"];
/// 矢印に添える文。
const ARROW_LABELS: [(f64, f64, &str); 9] = [
    (612.0, 36.0, "はい"),
    (306.0, 87.0, "いいえ：①から"),
    (834.0, 36.0, "不具合・変更"),
    (826.0, 199.0, "機能を足す"),
    (1088.0, 126.0, "はい"),
    (830.0, 126.0, "いいえ"),
    (330.0, 175.0, "影響する工程のうち、いちばん前から見直す"),
    (970.0, 426.0, "はい"),
    (850.0, 479.0, "いいえ"),
];

fn arrows() -> String {
    let mut svg: String = REQUEST_ARROWS.iter().map(|points| arrow(points)).collect();
    // 変更要求から、見直しを始める工程へ
    svg.push_str("<polyline points=\"635,180 130,180\" class=\"wfe\"/>");
    svg.extend(["130", "359", "603"].map(|x| arrow(&format!("{x},180 {x},228"))));
    for i in 0..STAGES.len() {
        let center = step_left(i) + STEP_WIDTH / 2.0;
        svg.push_str(&arrow(&format!("{center},296 {center},318")));
        if i + 1 < STAGES.len() {
            let right = step_left(i) + STEP_WIDTH;
            let middle = right + STEP_GAP / 2.0;
            svg.push_str(&arrow(&format!("{right},344 {middle},344 {middle},262 {},262", step_left(i + 1) - 2.0)));
        }
    }
    svg.extend(RELEASE_ARROWS.map(arrow));
    svg.extend(ARROW_LABELS.map(|(x, y, text)| format!("<text x=\"{x}\" y=\"{y}\" class=\"wfl-l\">{}</text>", esc(text))));
    svg
}

/// 工程の箱と、その下の確認の箱。
fn step_boxes(i: usize, step: &Step, now: Position) -> String {
    let left = step_left(i);
    let center = left + STEP_WIDTH / 2.0;
    let how = step.signoff.text();
    let (state, word) = match step.status {
        Some(SignoffStatus::Valid) => ("valid", format!("✓ {how}済み")),
        Some(SignoffStatus::Stale) => ("stale", format!("！ 再{how}が必要")),
        Some(SignoffStatus::Missing) | None => ("none", format!("○ 未{how}")),
    };
    let now_class = |position: Position| if now == position { " now" } else { "" };
    let mut step_box = format!(
        "<rect x=\"{left}\" y=\"230\" width=\"{STEP_WIDTH}\" height=\"66\" rx=\"8\" class=\"wfn st{}{}\"/><text x=\"{center}\" y=\"257\" class=\"wfs\">{}</text><text x=\"{center}\" y=\"280\" class=\"wfd\">{}</text>",
        if state == "valid" { " valid" } else { "" },
        now_class(Position::Making(i)),
        step.title,
        step.about
    );
    if step.status.is_some() {
        step_box = format!("<a href=\"{}\">{step_box}</a>", overview_href(&BundleName::of_stage(step.stage)));
    }
    format!(
        "{step_box}<rect x=\"{left}\" y=\"320\" width=\"{STEP_WIDTH}\" height=\"50\" rx=\"25\" class=\"wfn sig {state}{}\"/><text x=\"{center}\" y=\"340\" class=\"wfd\">人が{how}する</text><text x=\"{center}\" y=\"360\" class=\"wfk {state}\">{word}</text>",
        now_class(Position::Confirming(i))
    )
}

fn flow_svg(steps: &[Step], changes: usize, now: Position) -> String {
    let mut svg = String::from(
        "<svg viewBox=\"0 0 1206 512\" class=\"wfl\" role=\"img\" aria-label=\"作業の流れのフローチャートと、いまの位置\"><defs><marker id=\"wfa\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"wfah\"/></marker></defs>",
    );
    // 矢印は、箱の下に隠れるように先に描く
    svg.push_str(&arrows());
    svg.extend([
        node((20.0, 20.0), 170.0, Shape::End, &["依頼する"]),
        node((212.0, 20.0), 170.0, Shape::Plain, &["ストーリーを残し、", "確認の方法を選ぶ"]),
        node((402.0, 20.0), 190.0, Shape::Question, &["①〜③の確認は", "済んでいる？"]),
        node((638.0, 20.0), 152.0, Shape::Question, &["依頼の種類は？"]),
        node((878.0, 20.0), 190.0, Shape::Plain, &["記録して切り分ける"]),
        node((1108.0, 20.0), 88.0, Shape::End, &["終わり"]),
        node((880.0, 110.0), 190.0, Shape::Question, &["関わるテストが", "不合格？"]),
        node((1108.0, 110.0), 88.0, Shape::Plain, &["コードを", "直す"]),
        node((560.0, 110.0), 150.0, Shape::Plain, &["変更要求を書く"]),
    ]);
    svg.extend(steps.iter().enumerate().map(|(i, step)| step_boxes(i, step, now)));
    let shape = |position: Position| if now == position { Shape::Now } else { Shape::Plain };
    let waiting = format!("未承認 {changes} 件");
    let change_lines = ["人が変更要求を承認する", waiting.as_str()];
    svg.extend([
        node((996.0, 410.0), 190.0, Shape::Question, &["変更要求から来た？"]),
        node((752.0, 410.0), 190.0, shape(Position::ConfirmingChange), if changes > 0 { &change_lines } else { &change_lines[..1] }),
        node((508.0, 410.0), 190.0, shape(Position::Releasing), &["本番への取り込みを許可する"]),
        node((264.0, 410.0), 190.0, Shape::Plain, &["デモを作って見せる"]),
        node((20.0, 410.0), 190.0, Shape::End, &["依頼が終わる"]),
    ]);
    svg + &here_mark(now) + "</svg>"
}

/// いまの位置の箱に付ける札。
fn here_mark(now: Position) -> String {
    let (x, y) = match now {
        Position::Making(i) => (step_left(i), 230.0),
        Position::Confirming(i) => (step_left(i), 320.0),
        Position::ConfirmingChange => (752.0, 410.0),
        Position::Releasing => (508.0, 410.0),
    };
    format!(
        "<g class=\"wfp\"><rect x=\"{}\" y=\"{}\" width=\"76\" height=\"22\" rx=\"11\"/><text x=\"{}\" y=\"{}\">いまここ</text></g>",
        x - 8.0,
        y - 14.0,
        x + 30.0,
        y + 1.5
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, status: SignoffStatus) -> IndexRow {
        let bundle = BundleName::parse(name).expect("工程成果物の名前");
        IndexRow { bundle, signoff: SignoffKind::Approval, status, points: None, changed: 0, chars: None, next: String::new() }
    }

    #[test]
    fn position_is_the_first_unfinished_stage() {
        let at = |rows: &[IndexRow], tested| position(&steps(rows), rows.iter().filter(|row| row.bundle.stage() == Stage::Change).count(), tested);
        assert_eq!(at(&[], false), Position::Making(0));
        let mut rows = vec![row("field", SignoffStatus::Valid), row("strategy", SignoffStatus::Stale)];
        assert_eq!(at(&rows, false), Position::Confirming(1));
        rows = ["field", "strategy", "model", "feature"].map(|name| row(name, SignoffStatus::Valid)).to_vec();
        rows.push(row("verify", SignoffStatus::Missing));
        assert_eq!((at(&rows, false), at(&rows, true)), (Position::Making(4), Position::Confirming(4)));
        rows[4].status = SignoffStatus::Valid;
        assert_eq!(at(&rows, true), Position::Releasing);
        rows.push(row("change:CHG-0001", SignoffStatus::Missing));
        assert_eq!(at(&rows, true), Position::ConfirmingChange);
    }
}
