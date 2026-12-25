//! デモのページ：一覧と、選んだデモを再生する枠。

use std::collections::BTreeSet;

use super::demo_cards::demo_cards;
use super::{Section, portal_page, product_name};
use crate::showcase::domain::demo_script::DemoKind;
use crate::showcase::domain::demo_shelf::{ListedDemo, ShelfRow};
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::esc;

const DEMOS_JS: &str = include_str!("demos.js");

pub fn demos_page(given: &Materials, shelf: &[ShelfRow]) -> String {
    let demos = in_order(shelf);
    let introduction = format!(
        "<h1>デモ</h1><p class=\"lead\">{} を実際に動かして、音声付きのスライドで紹介します。<br>見たい紹介を押すと、このページの下で再生が始まります。</p>",
        esc(product_name(given))
    );
    let open = "<div style=\"max-width:960px;margin:0 auto\">";
    if demos.is_empty() {
        let none = "<div class=\"box mute\">デモはまだありません（検証まで済むと、AI が demo/ に作ります）</div>";
        return portal_page("デモ", Section::Demos, &format!("{open}{introduction}{none}"));
    }
    let first = demos.iter().find(|demo| demo.is_built);
    let (player, script) = first.map(|first| (player(first, &demos), format!("<script>{DEMOS_JS}</script>"))).unwrap_or_default();
    portal_page("デモ", Section::Demos, &format!("{open}{introduction}{}{player}</div>{script}", demo_cards(given, shelf)))
}

/// 一覧のデモ。ストーリーごとに、最新、最初に作ったときの版、変更点の順。同じデモは、最初に出る所にだけ入れる。
fn in_order<'a>(shelf: &[ShelfRow<'a>]) -> Vec<&'a ListedDemo> {
    let mut seen = BTreeSet::new();
    let demos = shelf.iter().flat_map(|row| match row {
        ShelfRow::Product(demo) | ShelfRow::Loose(demo) => vec![*demo],
        ShelfRow::Story { latest, history, duplicates, .. } => {
            let mut demos: Vec<&ListedDemo> = latest.iter().chain(history).chain(duplicates).copied().collect();
            demos.sort_by_key(|demo| (demo.kind != DemoKind::Story, demo.kind != DemoKind::InitialStory, &demo.change));
            demos
        }
    });
    demos.filter(|demo| seen.insert(demo.name.as_str())).collect()
}

/// 再生の枠。first は、何も選んでいないときに出すデモ。
fn player(first: &ListedDemo, demos: &[&ListedDemo]) -> String {
    let credits: BTreeSet<&str> = demos.iter().map(|demo| demo.credit.as_str()).filter(|credit| !credit.is_empty()).collect();
    format!(
        "<section class=\"dplay\" aria-live=\"polite\"><h2 id=\"dp-title\"></h2><p id=\"dp-sum\" class=\"mute\"></p><iframe id=\"player\" aria-label=\"デモの再生\" allow=\"autoplay\" data-src0=\"/demo/{}.html\"></iframe><p class=\"mute\">Space で再生・一時停止（止めた所から再開します）。← → で前後のセリフ、↑ ↓ で前後のスライド。読み上げは {}。</p></section>",
        esc(&first.name),
        credits.into_iter().map(esc).collect::<Vec<_>>().join("・")
    )
}
