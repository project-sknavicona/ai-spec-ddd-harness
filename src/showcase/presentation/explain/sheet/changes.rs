//! 「前回から変わったもの」の節。読み直す所だけが分かるようにする。

use crate::showcase::domain::materials::{Baseline, Materials, StageMaterial};
use crate::showcase::presentation::explain::detail::detail_page;
use crate::showcase::presentation::explain::diff::{base_label, compare};
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::parts::{EVERYTHING, detail_href, part_of};
use crate::showcase::presentation::explain::writer::{Place, Rendered};
use crate::specification::domain::bundle::Stage;
use crate::verdict::domain::confirmed::SignoffStatus;

/// 基点から変わった要素の節と、追加した・変えた・削除した数。
pub fn changed_elements(given: &Materials, stage: &StageMaterial, base: &Baseline) -> (String, (usize, usize, usize)) {
    let now = detail_page(given, stage, EVERYTHING);
    let before = detail_page(&base.materials, &base.stage, EVERYTHING);
    let found = compare(&now, &before);
    let link = |(id, label): &Place| format!("<li><a href=\"{}\">{}</a></li>", detail_href(&stage.name, &part_of(given, stage, id), id), esc(label));
    let name = |(_, label): &Place| format!("<li>{}</li>", esc(label));
    let list = |places: &[Place], item: &dyn Fn(&Place) -> String| match places {
        [] => "<li class=\"dim\">なし</li>".to_string(),
        places => places.iter().map(item).collect(),
    };
    let counts = found.counts();
    let section = format!(
        "<h2 id=\"diff\">前回から変わったもの（追加した {}・変えた {}・削除した {}）</h2><p class=\"lead2\">{}からの違いです。変わっていない要素は、読み直す必要はありません。詳細のページでは、追加した要素を緑、変えた要素を黄のマークで示し、変える前の内容を取り消し線で並べています。</p>\
<div class=\"dcols\"><div><b>追加した</b><ul>{}</ul></div><div><b>変えた</b><ul>{}</ul></div><div><b>削除した</b><ul>{}</ul></div></div>",
        counts.0,
        counts.1,
        counts.2,
        base_label(&base.label),
        list(&found.added, &link),
        list(&found.changed, &link),
        list(&found.removed, &name)
    );
    (section, counts)
}

/// 見比べる基点が無いときの節。ほかのページのリンクが指すので、節は必ず置き、比べていない理由を書く。
pub fn without_base(given: &Materials, stage: &StageMaterial) -> String {
    let state = given.signoff(&stage.name).map(|signoff| &signoff.state);
    let changed = state.map_or(&[][..], |state| &state.changed);
    let why = match given.status(&stage.name) {
        SignoffStatus::Valid => "今の内容は、前回の審査・承認のときから変わっていません。".to_string(),
        SignoffStatus::Stale if changed.is_empty() => format!(
            "この工程の内容は、前回の審査・承認のときから変わっていません。{}ため、確認し直しになっています。",
            esc(state.map_or("", |state| &state.reason)).trim_end_matches('。').replace("有効でない", "有効でなくなった")
        ),
        SignoffStatus::Stale => format!(
            "前回の記録の中身を git から取り出せないので、比較できません。前回から変わったファイル：{}",
            changed.iter().map(|path| esc(path)).collect::<Vec<_>>().join("、")
        ),
        SignoffStatus::Missing if stage.name.stage() == Stage::Change => "変える前のコミットを git から取り出せないので、比較できません。".to_string(),
        SignoffStatus::Missing => {
            "比較する前回の記録がありません（まだ一度も審査・承認していないため）。初めての審査・承認なので、上の「決めること」だけを見ればよい。".to_string()
        }
    };
    format!("<h2 id=\"diff\">前回から変わったもの</h2><p class=\"lead2\">{why}</p>")
}

/// ページの mark の所に、節を差し込む。
pub fn insert(mut page: Rendered, mark: &str, section: &str) -> Rendered {
    page.html = page.html.replace(mark, section);
    let at = page.places.iter().position(|(id, _)| id.starts_with("verify-")).unwrap_or(page.places.len());
    page.places.insert(at, ("diff".into(), "前回から変わったもの".into()));
    page
}
