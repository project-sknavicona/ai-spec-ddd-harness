//! 最初のページ：何の製品かと、どの資料から読めばよいか。

use super::{Section, portal_page, product_name, sentence_lines};
use crate::showcase::domain::demo_shelf::ListedDemo;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::esc;

pub fn top_page(given: &Materials, demos: &[ListedDemo]) -> String {
    let product = demos.iter().find(|demo| demo.kind.is_product());
    let length = product.filter(|demo| demo.is_built).map(|demo| format!("（{}）", demo.length())).unwrap_or_default();
    let name = esc(product_name(given));
    let body = format!(
        "<style>main>.notice{{max-width:960px;margin-left:auto;margin-right:auto}}</style><div style=\"max-width:960px;margin:0 auto\"><h1>{name}</h1><p class=\"lead\" style=\"font-size:17px;color:var(--fg);line-height:1.9\">{}</p>\
<p class=\"lead\">初めての方は、<b>① デモ → ② 要望 → ③ 設計資料</b> の順に読んでください。</p><div class=\"cards\">\
<a class=\"card\" href=\"/demo/\" style=\"--c:var(--d)\"><div class=\"n\">①</div><h2>デモ（まずここから）</h2><p>{name} を実際に動かして見せる、音声付きのスライドです{length}。</p></a>\
<a class=\"card\" href=\"/st/\" style=\"--c:var(--s)\"><div class=\"n\">②</div><h2>要望</h2><p>なぜ作ったのか。使う人が何に困っていて、何ができるようになったかを、まとめています。</p></a>\
<a class=\"card\" href=\"/spec/\" style=\"--c:var(--h)\"><div class=\"n\">③</div><h2>設計資料</h2><p>作り方を書いた設計の資料です。開発者や、設計をレビューする人向けです。</p></a></div></div>",
        sentence_lines(introduction(given, product))
    );
    portal_page(product_name(given), Section::Top, &body)
}

/// 製品の説明。製品のデモの紹介文、要約、仕様の目的の順に、書いてあるものを使う。
fn introduction<'a>(given: &'a Materials, product: Option<&'a ListedDemo>) -> &'a str {
    let purpose = given.spec.context_map.as_ref().map(|map| map.value.purpose.as_str());
    let written = [product.map(|demo| demo.about.as_str()), product.map(|demo| demo.summary.as_str()), purpose];
    written.into_iter().flatten().map(str::trim).find(|text| !text.is_empty()).unwrap_or_default()
}
