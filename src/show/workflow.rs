//! 作業の流れのフローチャート。README の図（「進み方」）と同じ流れを描き、いまどこにいるかと、工程ごとの審査・承認の状態を重ねる。
//! 位置は、一覧の行（工程成果物の状態）だけから決める。人の頭の中や、AI のセッションの状態は見ない。

use super::html::{IndexRow, bundle_name, escape as esc, signoff_tag};
use crate::signoff;

/// 工程 1 つ分の状態。
struct Stage {
    kind: &'static str,
    title: &'static str,
    what: &'static str,
    /// 工程の色と札に使う状態。工程成果物が複数あれば、いちばん遅れているもの。None は、まだ書いていない
    status: Option<String>,
    how: String,
    next: String,
}

/// いまの位置。
#[derive(Debug, PartialEq, Clone, Copy)]
enum Now {
    /// 工程の中身を作るところ（まだ書いていない・まだテストしていない）
    Make(usize),
    /// 工程の審査・承認
    Sign(usize),
    /// 変更要求の承認
    Change,
    /// 5 つの工程の確認が済んでいる
    Release,
}

const STAGES: [(&str, &str, &str); 5] = [
    ("field", "① 検査範囲", "何を検査するかを決める"),
    ("strategy", "② 戦略設計", "コンテキストと関係を決める"),
    ("model", "③ 戦術設計", "コンテキストごとの規則を決める"),
    ("feature", "④ 機能仕様", "要求と合格の条件を書く"),
    ("verify", "⑤ 実装と検証", "コードを書いてテストする"),
];

fn rank(st: &str) -> u8 {
    match st {
        signoff::VALID => 2,
        signoff::STALE => 1,
        _ => 0,
    }
}

fn stages(rows: &[IndexRow]) -> Vec<Stage> {
    STAGES
        .iter()
        .map(|(kind, title, what)| {
            let own = rows.iter().filter(|r| r.bundle.split(':').next() == Some(kind)).min_by_key(|r| rank(&r.status));
            let how = own.map(|r| r.how.clone()).unwrap_or_else(|| if matches!(*kind, "field" | "strategy") { "審査".into() } else { "承認".into() });
            Stage { kind, title, what, status: own.map(|r| r.status.clone()), how, next: own.map(|r| r.next.clone()).unwrap_or_default() }
        })
        .collect()
}

fn position(st: &[Stage], pending: usize, tested: bool) -> Now {
    for (i, x) in st.iter().enumerate() {
        match x.status.as_deref() {
            None => return Now::Make(i),
            Some(signoff::VALID) => {}
            // 実装と検証は、今のコードのテストの記録が無ければ、まだ確認に進めない
            Some(_) if x.kind == "verify" && !tested => return Now::Make(i),
            Some(_) => return Now::Sign(i),
        }
    }
    if pending > 0 { Now::Change } else { Now::Release }
}

/// フローチャートの図（figure）。tested は、今のコミットのテストの受領証があるか。
pub(super) fn figure(rows: &[IndexRow], tested: bool) -> String {
    let st = stages(rows);
    let pending = rows.iter().filter(|r| r.bundle.starts_with("change:") && r.status != signoff::VALID).count();
    let now = position(&st, pending, tested);
    let (cw, gap) = (190.0_f64, 54.0_f64);
    let cx = |i: usize| 20.0 + i as f64 * (cw + gap);
    let mut o = String::from(
        "<svg viewBox=\"0 0 1206 512\" class=\"wfl\" role=\"img\" aria-label=\"作業の流れのフローチャートと、いまの位置\"><defs><marker id=\"wfa\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"wfah\"/></marker></defs>",
    );
    let line = |pts: &str| format!("<polyline points=\"{pts}\" class=\"wfe\" marker-end=\"url(#wfa)\"/>");
    let label = |x: f64, y: f64, t: &str| format!("<text x=\"{x}\" y=\"{y}\" class=\"wfl-l\">{}</text>", esc(t));
    // 矢印（箱より先に描き、箱の下に置く）
    for p in ["190,42 212,42", "382,42 402,42", "592,42 638,42", "790,42 878,42", "973,64 973,108", "1070,132 1106,132", "1166,110 1166,66", "880,132 712,132", "497,64 497,92 115,92 115,228", "775,64 775,204 832,204 832,228", "635,154 635,180 862,180 862,228"] {
        o.push_str(&line(p));
    }
    // 見直し始める工程へ（変更要求から ①〜④ のどれか）
    o.push_str("<polyline points=\"635,180 130,180\" class=\"wfe\"/>");
    for x in [130.0, 359.0, 603.0] {
        o.push_str(&line(&format!("{x},180 {x},228")));
    }
    for i in 0..5 {
        let c = cx(i) + cw / 2.0;
        o.push_str(&line(&format!("{c},296 {c},318")));
        if i < 4 {
            let (r, m, l) = (cx(i) + cw, cx(i) + cw + gap / 2.0, cx(i + 1));
            o.push_str(&line(&format!("{r},344 {m},344 {m},262 {},262", l - 2.0)));
        }
    }
    for p in ["1091,370 1091,408", "996,432 944,432", "752,432 700,432", "508,432 456,432", "264,432 212,432", "1091,454 1091,484 603,484 603,456"] {
        o.push_str(&line(p));
    }
    for (x, y, t) in [(612.0, 36.0, "はい"), (306.0, 87.0, "いいえ：①から"), (834.0, 36.0, "不具合・変更"), (826.0, 199.0, "機能を足す"), (1088.0, 126.0, "はい"), (830.0, 126.0, "いいえ"), (330.0, 175.0, "影響する工程のうち、いちばん前から見直す"), (970.0, 426.0, "はい"), (850.0, 479.0, "いいえ")] {
        o.push_str(&label(x, y, t));
    }
    // 上の段：依頼の受け付けと切り分け
    let node = |x: f64, y: f64, w: f64, cls: &str, lines: &[&str]| -> String {
        let h = 44.0;
        let shape = match cls {
            "q" => format!("<polygon points=\"{},{y} {},{y} {},{} {},{} {},{} {x},{}\" class=\"wfn q\"/>", x + 12.0, x + w - 12.0, x + w, y + h / 2.0, x + w - 12.0, y + h, x + 12.0, y + h, y + h / 2.0),
            _ => format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{}\" class=\"wfn {cls}\"/>", if cls == "end" { 22 } else { 6 }),
        };
        let y0 = y + h / 2.0 + 5.0 - (lines.len() as f64 - 1.0) * 8.0;
        let t: String = lines.iter().enumerate().map(|(i, l)| format!("<text x=\"{}\" y=\"{}\" class=\"wft\">{}</text>", x + w / 2.0, y0 + i as f64 * 16.0, esc(l))).collect();
        format!("<g>{shape}{t}</g>")
    };
    o.push_str(&node(20.0, 20.0, 170.0, "end", &["依頼する"]));
    o.push_str(&node(212.0, 20.0, 170.0, "", &["ストーリーを残し、", "確認の方法を選ぶ"]));
    o.push_str(&node(402.0, 20.0, 190.0, "q", &["①〜③の確認は", "済んでいる？"]));
    o.push_str(&node(638.0, 20.0, 152.0, "q", &["依頼の種類は？"]));
    o.push_str(&node(878.0, 20.0, 190.0, "", &["記録して切り分ける"]));
    o.push_str(&node(1108.0, 20.0, 88.0, "end", &["終わり"]));
    o.push_str(&node(880.0, 110.0, 190.0, "q", &["関わるテストが", "不合格？"]));
    o.push_str(&node(1108.0, 110.0, 88.0, "", &["コードを", "直す"]));
    o.push_str(&node(560.0, 110.0, 150.0, "", &["変更要求を書く"]));
    // 真ん中の段：5 つの工程と、その審査・承認
    for (i, x) in st.iter().enumerate() {
        let (l, c) = (cx(i), cx(i) + cw / 2.0);
        let state = match x.status.as_deref() {
            Some(signoff::VALID) => "valid",
            Some(signoff::STALE) => "stale",
            _ => "none",
        };
        let on = |n: Now| if now == n { " now" } else { "" };
        let body = format!(
            "<rect x=\"{l}\" y=\"230\" width=\"{cw}\" height=\"66\" rx=\"8\" class=\"wfn st{}{}\"/><text x=\"{c}\" y=\"257\" class=\"wfs\">{}</text><text x=\"{c}\" y=\"280\" class=\"wfd\">{}</text>",
            if state == "valid" { " valid" } else { "" },
            on(Now::Make(i)),
            esc(x.title),
            esc(x.what)
        );
        o.push_str(&if x.status.is_some() { format!("<a href=\"/s/{}\">{body}</a>", x.kind) } else { body });
        let word = match state {
            "valid" => format!("✓ {}済み", x.how),
            "stale" => format!("！ 再{}が必要", x.how),
            _ => format!("○ 未{}", x.how),
        };
        o.push_str(&format!("<rect x=\"{l}\" y=\"320\" width=\"{cw}\" height=\"50\" rx=\"25\" class=\"wfn sig {state}{}\"/><text x=\"{c}\" y=\"340\" class=\"wfd\">人が{}する</text><text x=\"{c}\" y=\"360\" class=\"wfk {state}\">{word}</text>", on(Now::Sign(i)), esc(&x.how)));
    }
    // 下の段：取り込みとお披露目
    o.push_str(&node(996.0, 410.0, 190.0, "q", &["変更要求から来た？"]));
    let cls = |n: Now| if now == n { "now" } else { "" };
    let ch = if pending > 0 { format!("未承認 {pending} 件") } else { String::new() };
    let mut l = vec!["人が変更要求を承認する"];
    if pending > 0 {
        l.push(&ch);
    }
    o.push_str(&node(752.0, 410.0, 190.0, cls(Now::Change), &l));
    o.push_str(&node(508.0, 410.0, 190.0, cls(Now::Release), &["本番への取り込みを許可する"]));
    o.push_str(&node(264.0, 410.0, 190.0, "", &["デモを作って見せる"]));
    o.push_str(&node(20.0, 410.0, 190.0, "end", &["依頼が終わる"]));
    // いまここ
    let (nx, ny) = match now {
        Now::Make(i) => (cx(i), 230.0),
        Now::Sign(i) => (cx(i), 320.0),
        Now::Change => (752.0, 410.0),
        Now::Release => (508.0, 410.0),
    };
    o.push_str(&format!("<g class=\"wfp\"><rect x=\"{}\" y=\"{}\" width=\"76\" height=\"22\" rx=\"11\"/><text x=\"{}\" y=\"{}\">いまここ</text></g></svg>", nx - 8.0, ny - 14.0, nx + 30.0, ny + 1.5));
    let (place, next) = match now {
        Now::Make(i) if st[i].kind == "verify" && st[i].status.is_some() => (format!("{} を進めているところ", st[i].title), "今のコードのテストの記録（受領証）がまだありません。sdh attest でテストを実行して、記録を残します。".to_string()),
        Now::Make(i) => (format!("{} を書いているところ", st[i].title), format!("{}。", st[i].what)),
        Now::Sign(i) => (format!("{} の{}を待っているところ", st[i].title, st[i].how), format!("{}。", st[i].next.replace("右の「決めること」", "下の表の「人が決めること」"))),
        Now::Change => ("変更要求の承認を待っているところ".to_string(), format!("{pending} 件の変更要求を承認します。")),
        Now::Release => ("5 つの工程の確認が済んだところ".to_string(), "オーソライザー（取り込みを許可する人）が、本番への取り込みを許可します。許可とデモが済んだかは、仕様からは分からないので、この図には出ません。".to_string()),
    };
    let tag = match now {
        Now::Sign(i) => signoff_tag(&st[i].how, st[i].status.as_deref().unwrap_or("")),
        _ => String::new(),
    };
    let more = if pending > 0 && now != Now::Change { format!("ほかに、承認していない{}が {pending} 件あります。", bundle_name("change")) } else { String::new() };
    format!(
        "<figure class=\"pfig wflow\"><p class=\"wfnow\"><b>いまここ</b> <span class=\"wfpl\">{}</span> {tag}<br><span class=\"wfnx\">次にすること：{} {}</span></p><div class=\"scroll\">{o}</div><figcaption>作業の流れです。橙の太い枠が、いまの位置です。角の丸い箱が、人が確認するところです。前の工程が、後の工程の前提です。前の工程が変わると、後の工程の審査・承認は失効して、確認し直しになります。①〜⑤の箱を押すと、その工程の概要が開きます。</figcaption></figure>",
        esc(&place),
        esc(&next),
        esc(&more)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(b: &str, st: &str) -> IndexRow {
        IndexRow { bundle: b.into(), how: "承認".into(), status: st.into(), ..Default::default() }
    }

    // いまの位置：確認が済んでいない、いちばん前の工程。
    #[test]
    fn position_is_the_first_stage_not_confirmed() {
        let at = |rows: &[IndexRow], tested| {
            let n = rows.iter().filter(|r| r.bundle.starts_with("change:") && r.status != signoff::VALID).count();
            position(&stages(rows), n, tested)
        };
        assert_eq!(at(&[], false), Now::Make(0));
        let v = signoff::VALID;
        assert_eq!(at(&[row("field", v), row("strategy", signoff::STALE), row("model", v)], true), Now::Sign(1));
        let mut all: Vec<IndexRow> = ["field", "strategy", "model", "feature"].iter().map(|b| row(b, v)).collect();
        assert_eq!(at(&all, true), Now::Make(4));
        all.push(row("verify", "none"));
        assert_eq!(at(&all, false), Now::Make(4));
        assert_eq!(at(&all, true), Now::Sign(4));
        all[4] = row("verify", v);
        assert_eq!(at(&all, true), Now::Release);
        all.push(row("change:CHG-0001", "none"));
        assert_eq!(at(&all, true), Now::Change);
        // 図には「いまここ」が 1 つだけ出る
        let h = figure(&all, true);
        assert_eq!(h.matches("class=\"wfp\"").count(), 1);
        assert_eq!(h.matches(" now\"").count(), 1, "{h}");
        assert!(h.contains("未承認 1 件"), "{h}");
    }
}
