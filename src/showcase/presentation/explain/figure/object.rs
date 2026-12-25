//! オブジェクト図：流れがやり取りする値を、コンテキストごとの書き方で並べる。

use super::MovingFigure;
use super::flows::{value_in, visits};
use super::spoken::line;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::context_view::{context_color, context_title};
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::labels::term_of;
use crate::specification::domain::flow::{Flow, FlowStep};

/// コンテキスト 1 つでの、値の書き方。
struct WrittenValue<'a> {
    title: String,
    color: &'static str,
    /// 受け取るときの関係
    via: &'a str,
    convention: String,
}

fn written_values<'a>(given: &Materials, flow: &'a Flow) -> Vec<WrittenValue<'a>> {
    let written = |context: &str| {
        let items = value_in(given, context, &flow.carries).into_iter().flat_map(|value| &value.convention);
        let html: String = items.map(|(key, written)| format!("<div>{} = {}</div>", esc(key), esc(written))).collect();
        if html.is_empty() { "<div class=\"dim\">（規約の書き込みなし）</div>".to_string() } else { html }
    };
    let value = |step: &'a FlowStep| WrittenValue {
        title: context_title(given, &step.context),
        color: context_color(given, &step.context),
        via: &step.via,
        convention: written(&step.context),
    };
    visits(flow).map(value).collect()
}

/// 流れのオブジェクト図。値が 2 つ以上のコンテキストを通らなければ空。
pub fn object_figure(given: &Materials, flow: &Flow) -> String {
    let values = written_values(given, flow);
    if values.len() < 2 {
        return String::new();
    }
    let count = values.len();
    let mut row = String::new();
    let mut notes = vec![];
    for (i, value) in values.iter().enumerate() {
        let WrittenValue { title, color, via, convention } = value;
        let previous = i.checked_sub(1).map(|before| &values[before]);
        if previous.is_some() {
            row.push_str(&format!("<span class=\"uobj-ar\" data-seq=\"{i}\"><small>{}</small>→</span>", esc(via)));
        }
        row.push_str(&format!(
            "<div class=\"uobj\" style=\"--c:{color}\" data-seq=\"{i}\"><div class=\"uobj-h\"><u>{}での書き方</u></div><div class=\"uobj-a\">{convention}</div></div>",
            esc(title)
        ));
        let from = match previous {
            Some(p) => line(given, &format!("{} から、関係 {} で受け取りました。", esc(&p.title), esc(via)), &format!("{}から受け取りました。", p.title)),
            None => line(given, "ここから始まります。", ""),
        };
        let compared = match previous {
            None => String::new(),
            Some(p) if p.convention != *convention => line(given, "前のコンテキストと書き方が<b>違います</b>（変換）。", "前のコンテキストと、書き方が違います。"),
            Some(_) => line(given, "前のコンテキストと同じ書き方です。", "書き方は、前のコンテキストと同じです。"),
        };
        let n = i + 1;
        let heading = line(given, &format!("<b>{}での書き方</b>", esc(title)), &format!("手順{n}。{title}です。"));
        notes.push((format!("seq:{i}"), format!("<div class=\"ist\">{n} / {count}</div>{heading}{from}<div class=\"uobj-a\">{convention}</div>{compared}")));
    }
    let carries = term_of(given, &flow.carries);
    let same = values.iter().all(|value| value.convention == values[0].convention);
    MovingFigure {
        bar: format!("<span class=\"iseq-ui\"><button type=\"button\" class=\"iseq-p\">▶ 再生</button><input type=\"range\" class=\"iseq-r\" min=\"0\" max=\"{}\" value=\"0\" aria-label=\"手順\"></span>", count - 1),
        stage: format!("<div class=\"uobjs\">{row}</div>"),
        hint: format!("「▶ 再生」を押すと、値「{carries}」がコンテキストを順に渡り、コンテキストごとの書き方を強調します。つまみを動かすと、1 手順ずつ前後に移れます。"),
        notes,
        caption: format!(
            "オブジェクト図（流れ {}：{}）。流れがやり取りする値「{carries}」の 1 つの実体を、受け取るコンテキストごとに、そのコンテキストの規約（属性 = 値）で書いたものです。矢印の上は、やり取りに使う関係です。{}",
            esc(&flow.id),
            esc(&flow.title),
            if same { "この流れでは、どのコンテキストでも同じ書き方です（書き方を変える変換が無い）。" } else { "" }
        ),
        attrs: " data-g=\"object\"".into(),
        ..MovingFigure::default()
    }
    .html()
}
