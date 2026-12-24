//! 公開契約の表。このシステムが外部に公開しているもの（context-map.yaml の public_contracts）と、
//! このシステムが使っている外部の公開契約（field.yaml の external_contracts と、context-map.yaml の external）。

use super::html::escape as esc;
use crate::spec::{ContractItem, Spec};

/// 契約 1 つ分（公開する側も使う側も、同じ形に起こす）。
pub(super) struct Card {
    pub id: String,
    pub name: String,
    /// 見出しの下に並べる欄（見出し・HTML）
    pub rows: Vec<(&'static str, String)>,
    /// 項目の表の見出しと、項目ごとの欄（1 列目は名前）
    pub heads: &'static [&'static str],
    pub items: Vec<Vec<String>>,
    /// 概要の表に出す、3 列目（公開しているものは受け持つコンテキスト、使っているものは提供元）と種類
    pub who: String,
    pub kind: String,
}

const USED_HEADS: &[&str] = &["項目", "内容"];
const PUBLIC_HEADS: &[&str] = &["項目", "内容", "データの型と内容", "変えるリスク"];

fn items(xs: &[ContractItem]) -> Vec<Vec<String>> {
    xs.iter().map(|x| vec![x.name.clone(), x.description.clone()]).collect()
}

fn ctxs(s: &Spec, xs: &[String]) -> String {
    xs.iter().map(|c| esc(&super::ctx_label(s, c))).collect::<Vec<_>>().join("、")
}

/// この公開契約に依存する機能（要求の touches.contracts から逆に引く）。
fn features(s: &Spec, name: &str) -> String {
    let xs: Vec<String> = s
        .features
        .iter()
        .filter(|f| f.value.status != "deprecated" && f.value.requirements.iter().filter_map(|r| r.touches.as_ref()).any(|t| t.contracts.iter().any(|c| c == name)))
        .map(|f| esc(&format!("{}（{}）", f.value.id, f.value.title)))
        .collect();
    if xs.is_empty() { "―（依存を書いた機能仕様はありません）".into() } else { xs.join("、") }
}

fn link(u: &str) -> String {
    if u.starts_with("https://") || u.starts_with("http://") { format!("<a href=\"{0}\" rel=\"noreferrer\">{0}</a>", esc(u)) } else { esc(u) }
}

/// 外部に公開しているもの。書いていなければ None（「無い」と書いてあれば、空の一覧）。
pub(super) fn public(s: &Spec) -> Option<Vec<Card>> {
    let list = s.context_map.as_ref()?.value.public_contracts.as_ref()?;
    Some(
        list.iter()
            .enumerate()
            .map(|(i, c)| {
                let mut rows = vec![("種類", esc(&c.kind))];
                if !c.contexts.is_empty() {
                    rows.push(("受け持つコンテキスト", ctxs(s, &c.contexts)));
                }
                if !c.document.is_empty() {
                    rows.push(("くわしい説明", link(&c.document)));
                }
                let who = if c.contexts.is_empty() { "―".to_string() } else { c.contexts.iter().map(|x| super::ctx_label(s, x)).collect::<Vec<_>>().join("、") };
                Card { id: format!("public-{}", i + 1), name: c.name.clone(), rows, heads: PUBLIC_HEADS, items: c.items.iter().map(|x| vec![x.name.clone(), x.description.clone(), x.data.clone(), x.change_risk.clone()]).collect(), who, kind: c.kind.clone() }
            })
            .collect(),
    )
}

/// 使っている外部の公開契約。どこにも書いていなければ None。
pub(super) fn used(s: &Spec) -> Option<Vec<Card>> {
    let list = s.field.as_ref().and_then(|f| f.value.external_contracts.as_ref());
    let ext: Vec<_> = s.context_map.iter().flat_map(|m| m.value.contexts.iter()).filter_map(|c| c.external.as_ref().map(|e| (c, e))).collect();
    if list.is_none() && ext.is_empty() {
        return None;
    }
    let mut out = vec![];
    for c in list.into_iter().flatten() {
        let mut rows = vec![("種類", esc(&c.kind)), ("提供元", esc(&c.provider))];
        if !c.version.is_empty() {
            rows.push(("前提にするバージョン", esc(&c.version)));
        }
        if !c.contexts.is_empty() {
            rows.push(("使うコンテキスト", ctxs(s, &c.contexts)));
        }
        rows.push(("依存する機能", features(s, &c.name)));
        if !c.check.is_empty() {
            rows.push(("変わったときの気づき方", esc(&c.check)));
        }
        if !c.document.is_empty() {
            rows.push(("提供元の仕様書", link(&c.document)));
        }
        out.push(Card { id: format!("uses-{}", out.len() + 1), name: c.name.clone(), rows, heads: USED_HEADS, items: items(&c.items), who: c.provider.clone(), kind: c.kind.clone() });
    }
    // 仕様書のコピーを置いて sdh が照合している外部のシステム（戦略設計の external）
    for (c, e) in ext {
        let mut rows = vec![("種類", "sdh が仕様書のコピーと照合している外部のシステム".to_string()), ("提供元", esc(&e.provider)), ("前提にするバージョン", esc(&e.version)), ("仕様書のコピー", format!("<code>{}</code>", esc(&e.snapshot)))];
        rows.push(("依存する機能", features(s, &c.name)));
        if !e.source.is_empty() {
            rows.push(("提供元の仕様書", link(&e.source)));
        }
        let its = e.uses.iter().map(|u| vec![u.name.clone(), format!("使う項目：{}", u.fields.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join("、"))]).collect();
        out.push(Card { id: format!("uses-{}", out.len() + 1), name: if c.title.is_empty() { c.name.clone() } else { c.title.clone() }, rows, heads: USED_HEADS, items: its, who: e.provider.clone(), kind: "照合している外部のシステム".into() });
    }
    Some(out)
}
