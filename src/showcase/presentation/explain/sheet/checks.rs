//! 要チェック項目のページ：工程 1 つの要判断事項を、見つけた規則と一緒に並べる。

use super::question::{point_body, rule_note};
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::frame::{Here, navigation, solo_page};
use crate::showcase::presentation::explain::labels::{bundle_title, usual_signoff, with_no};
use crate::showcase::presentation::explain::multiline::MultilineValues;
use crate::showcase::presentation::explain::parts::sheet_href;
use crate::verdict::domain::decision_point::DecisionPoint;

pub fn checks_page(given: &Materials, stage: &StageMaterial) -> String {
    let values = MultilineValues::of(&stage.files);
    let name = bundle_title(&stage.name);
    let mut body = format!(
        "{}<h1>{}<span class=\"sub\">要チェック項目（{}のときに人が決めること）</span></h1><p class=\"lead2\">sdh コマンドの規則が見つけたものです。「要判断事項の一覧で見る」を押すと、要判断事項の一覧の該当する場所へ移ります。</p>",
        navigation(Some(&stage.name), Here::Checks),
        esc(&name),
        usual_signoff(stage.name.stage()).text()
    );
    // 確認の済んだ工程の項目は一覧に無いので、工程の見出しへ移る
    let is_confirmed = given.is_confirmed(&stage.name);
    let item = |(i, point): (usize, &DecisionPoint)| {
        let place = if is_confirmed { String::new() } else { format!("#q-{}", i + 1) };
        format!(
            "<li>{} <a class=\"go\" href=\"{}{place}\">要判断事項の一覧で見る</a>{}{}</li>",
            values.quoted(&point.title),
            sheet_href(&stage.name),
            point_body(&values, point),
            rule_note(point)
        )
    };
    let items: String = stage.points.iter().enumerate().map(item).collect();
    body.push_str(&if items.is_empty() { "<p>要チェック項目はありません。</p>".to_string() } else { format!("<ol class=\"checks\">{items}</ol>") });
    solo_page(&format!("{}要チェック項目", with_no(&name)), &body)
}
