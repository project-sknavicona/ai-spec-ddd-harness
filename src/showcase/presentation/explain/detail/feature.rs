//! 機能仕様の全文：目的、要求と理由、受入基準。

use crate::showcase::presentation::explain::escape::{code, codes, head_of};
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::showcase::presentation::explain::yaml_notes::{NotedFile, inline_notes, notes_html};
use crate::specification::domain::feature::{Acceptance, Feature};

/// 受入基準の「期待する結果」の列の見出し。
pub const EXPECTED: &str = "期待する結果（どうあるべきか）";

/// 要求ごとの受入基準。
pub fn acceptances_of<'a>(feature: &'a Feature, requirement: &str) -> Vec<&'a Acceptance> {
    feature.acceptance.iter().filter(|a| a.requirement == requirement).collect()
}

/// 要求が無い受入基準。
pub fn acceptances_without_requirement(feature: &Feature) -> Vec<&Acceptance> {
    feature.acceptance.iter().filter(|a| !feature.requirements.iter().any(|r| r.id == a.requirement)).collect()
}

/// 機能仕様 1 つ。
pub fn feature(page: &mut PageWriter, f: &Feature, file: &NotedFile) {
    page.h2(&format!("feat-{}", f.id), &format!("機能仕様 {}：{}", f.id, f.title));
    let id = page.id(&format!("why-{}", f.id), &format!("{} の目的", f.id));
    let purpose = if f.purpose.trim().is_empty() {
        "<p class=\"whymiss\">書かれていません（機能仕様の purpose）。誰の、どんな困りごとを解く機能かが残らないと、将来この機能を残すべきかを判断できません。</p>".to_string()
    } else {
        format!("<p>{}</p>", page.values.text(&f.purpose))
    };
    page.push(&format!("<div class=\"why\"{id}><div class=\"whyh\">この機能の目的（何のための機能か）</div>{purpose}</div>"));
    page.push(&notes_html(&file.key_notes(&["requirements"])));
    for (i, r) in f.requirements.iter().enumerate() {
        page.h3_labeled(&format!("req-{}", r.id), &format!("要求 {}", r.id), &format!("要求 {}：{}", r.id, head_of(&r.ears, 30)));
        page.push(&inline_notes(&file.item_notes(&["requirements"], i)));
        let touches = r.touches.as_ref().map(|t| {
            format!("コンテキスト {}　要素 {}　流れ {}　依存する公開契約 {}", page.values.or_dash(&t.context), codes(&t.elements), codes(&t.flows), codes(&t.contracts))
        });
        page.push(&format!(
            "<table class=\"kv\"><tr><th>要求</th><td>{}</td></tr><tr><th>理由</th><td>{}</td></tr><tr><th>関わるもの</th><td>{}</td></tr></table>",
            page.values.text(&r.ears),
            page.rationale(&r.rationale, &r.basis),
            touches.as_deref().unwrap_or("―")
        ));
        let acceptances = acceptances_of(f, &r.id);
        if acceptances.is_empty() {
            continue;
        }
        page.table_head(&["受入基準", "前提", "操作", EXPECTED]);
        for a in acceptances {
            let cells = [code(&a.id), page.values.text(&a.given), page.values.text(&a.when), page.values.text(&a.then)];
            page.tr(&format!("ac-{}", a.id), &format!("受入基準 {}：{}", a.id, head_of(&a.then, 30)), &cells);
        }
        page.table_end();
    }
    let orphans = acceptances_without_requirement(f);
    if !orphans.is_empty() {
        page.h3(&format!("sec-ac-other-{}", f.id), "要求の無い受入基準");
        page.table_head(&["受入基準", "要求", "前提", "操作", EXPECTED]);
        for a in orphans {
            let cells = [code(&a.id), code(&a.requirement), page.values.text(&a.given), page.values.text(&a.when), page.values.text(&a.then)];
            page.tr(&format!("ac-{}", a.id), &format!("受入基準 {}", a.id), &cells);
        }
        page.table_end();
    }
}
