//! 公開契約：外部に公開しているものと、使っている外部のもの。どちらも同じ形に起こす。

use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::{code, esc};
use crate::showcase::presentation::explain::parts::{WHOLE, detail_href};
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::context_map::{Context, External, PublicContract};
use crate::specification::domain::field::ExternalContract;
use crate::verdict::domain::decision_point::wording::context_label;

const PUBLIC_LEAD: &str = "公開契約とは、このシステムの外にいる人やプログラムが、そのまま使えることを前提にしているものです（コマンド・設定ファイル・API など）。変えると外に影響が出るので、項目ごとに、データの型と内容から想定した「変えるリスク」も書いています。誰が使っているかは、公開する側からは把握できないので書いていません。";
const USED_LEAD: &str = "このシステムが動くために使っている、外部の API・サービス・OS の機能と、そのうち使っている操作です。提供元が変えると、このシステムが動かなくなるおそれがあります。提供元の内部の動きは、下の「検査しないもの」にあります。";

/// 契約の向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractSide {
    /// 外部に公開しているもの。戦略設計に書く
    Public,
    /// 使っている外部のもの。検査範囲と戦略設計に書く
    Used,
}

/// 契約 1 つの表示。
pub struct ContractCard {
    /// 全文のページの中の場所
    id: String,
    name: String,
    kind: String,
    /// 受け持つコンテキストか、提供元
    owner: String,
    /// 見出しの下に並べる欄の、見出しと HTML
    rows: Vec<(&'static str, String)>,
    /// 項目ごとの欄。先頭は名前
    items: Vec<Vec<String>>,
}

impl ContractSide {
    /// 仕様にある契約。どこにも書いていなければ None、無いと書いてあれば空。
    pub fn cards(self, given: &Materials) -> Option<Vec<ContractCard>> {
        match self {
            ContractSide::Public => {
                let contracts = given.spec.context_map.as_ref()?.value.public_contracts.as_ref()?;
                Some(contracts.iter().enumerate().map(|(i, contract)| public_card(given, i + 1, contract)).collect())
            }
            ContractSide::Used => used_cards(given),
        }
    }

    fn title(self) -> &'static str {
        match self {
            ContractSide::Public => "外部に公開しているもの（公開契約）",
            ContractSide::Used => "使っている外部の公開契約",
        }
    }

    /// 無いと書いてあるときの文。
    fn none(self) -> &'static str {
        match self {
            ContractSide::Public => "外部に公開しているものはありません（仕様に明記）。",
            ContractSide::Used => "外部の公開契約は使っていません（仕様に明記）。",
        }
    }

    /// 全文の節。契約ごとに、欄と、項目の表を並べる。
    pub fn section(self, page: &mut PageWriter, given: &Materials) {
        let (id, lead, columns): (_, _, &[&str]) = match self {
            ContractSide::Public => ("sec-public", PUBLIC_LEAD, &["項目", "内容", "データの型と内容", "変えるリスク"]),
            ContractSide::Used => ("field-uses", USED_LEAD, &["項目", "内容"]),
        };
        let cards = self.cards(given);
        let count = cards.as_ref().map_or(0, Vec::len);
        page.h2(id, &format!("{}{}", self.title(), if count > 0 { format!("（{count} 件）") } else { String::new() }));
        page.push(&format!("<p class=\"lead2\">{lead}</p>"));
        let Some(cards) = cards else { return page.push("<p class=\"whymiss\">書かれていません。</p>") };
        if cards.is_empty() {
            page.push(&format!("<p>{}</p>", self.none()));
        }
        for card in cards {
            page.h3(&card.id, &card.name);
            let rows: String = card.rows.iter().map(|(title, value)| format!("<tr><th>{title}</th><td>{value}</td></tr>")).collect();
            page.push(&format!("<table class=\"kv\">{rows}</table>"));
            page.table_head(columns);
            for (i, item) in card.items.iter().enumerate() {
                let cells: Vec<String> = item.iter().enumerate().map(|(column, value)| if column == 0 { code(value) } else { page.values.text(value) }).collect();
                page.tr(&format!("{}-{}", card.id, i + 1), &format!("{} {}", card.name, item[0]), &cells);
            }
            page.table_end();
        }
    }

    /// 概要の節。契約ごとに 1 行。
    pub fn summary(self, page: &mut PageWriter, given: &Materials) {
        let (id, owner, stage) = match self {
            ContractSide::Public => ("sheet-public", "受け持つコンテキスト", Stage::Strategy),
            ContractSide::Used => ("sheet-uses", "提供元", Stage::Field),
        };
        page.h3(id, self.title());
        let Some(cards) = self.cards(given) else { return page.push("<p class=\"whymiss\">書かれていません。</p>") };
        if cards.is_empty() {
            return page.push(&format!("<p>{}</p>", self.none()));
        }
        page.table_head(&["名前", "種類", owner, "項目"]);
        for card in cards {
            let name = format!("<a href=\"{}\">{}</a>", detail_href(&BundleName::of_stage(stage), WHOLE, &card.id), esc(&card.name));
            page.tr(&format!("sum-{}", card.id), &format!("要約 {}", card.name), &[name, esc(&card.kind), esc(&card.owner), format!("{} 件", card.items.len())]);
        }
        page.table_end();
    }
}

fn labels(given: &Materials, contexts: &[String]) -> String {
    contexts.iter().map(|context| context_label(&given.spec, context)).collect::<Vec<_>>().join("、")
}

fn link(url: &str) -> String {
    if url.starts_with("https://") || url.starts_with("http://") { format!("<a href=\"{0}\" rel=\"noreferrer\">{0}</a>", esc(url)) } else { esc(url) }
}

/// 値を書いた欄だけを足す。
fn add_written(rows: &mut Vec<(&'static str, String)>, title: &'static str, value: String) {
    if !value.is_empty() {
        rows.push((title, value));
    }
}

fn public_card(given: &Materials, number: usize, contract: &PublicContract) -> ContractCard {
    let owner = labels(given, &contract.contexts);
    let mut rows = vec![("種類", esc(&contract.kind))];
    add_written(&mut rows, "受け持つコンテキスト", esc(&owner));
    add_written(&mut rows, "くわしい説明", link(&contract.document));
    ContractCard {
        id: format!("public-{number}"),
        name: contract.name.clone(),
        kind: contract.kind.clone(),
        owner: if contract.contexts.is_empty() { "―".into() } else { owner },
        rows,
        items: contract.items.iter().map(|x| vec![x.name.clone(), x.description.clone(), x.data.clone(), x.change_risk.clone()]).collect(),
    }
}

/// 使っている外部のもの。検査範囲に書いたものの後に、戦略設計で仕様書のコピーを置いたものを並べる。
fn used_cards(given: &Materials) -> Option<Vec<ContractCard>> {
    let written = given.spec.field.as_ref().and_then(|d| d.value.external_contracts.as_ref());
    let contexts = given.spec.context_map.iter().flat_map(|d| &d.value.contexts);
    let compared: Vec<_> = contexts.filter_map(|context| Some((context, context.external.as_ref()?))).collect();
    if written.is_none() && compared.is_empty() {
        return None;
    }
    let mut cards: Vec<ContractCard> = written.into_iter().flatten().map(|contract| used_card(given, contract)).collect();
    cards.extend(compared.into_iter().map(|(context, external)| compared_card(given, context, external)));
    for (i, card) in cards.iter_mut().enumerate() {
        card.id = format!("uses-{}", i + 1);
    }
    Some(cards)
}

fn used_card(given: &Materials, contract: &ExternalContract) -> ContractCard {
    let mut rows = vec![("種類", esc(&contract.kind)), ("提供元", esc(&contract.provider))];
    add_written(&mut rows, "前提にするバージョン", esc(&contract.version));
    add_written(&mut rows, "使うコンテキスト", esc(&labels(given, &contract.contexts)));
    rows.push(("依存する機能", depending_features(given, &contract.name)));
    add_written(&mut rows, "変わったときの気づき方", esc(&contract.check));
    add_written(&mut rows, "提供元の仕様書", link(&contract.document));
    ContractCard {
        id: String::new(),
        name: contract.name.clone(),
        kind: contract.kind.clone(),
        owner: contract.provider.clone(),
        rows,
        items: contract.items.iter().map(|x| vec![x.name.clone(), x.description.clone()]).collect(),
    }
}

/// 仕様書のコピーを置いて、sdh が照合している外部のシステム。
fn compared_card(given: &Materials, context: &Context, external: &External) -> ContractCard {
    let mut rows = vec![
        ("種類", "sdh が仕様書のコピーと照合している外部のシステム".to_string()),
        ("提供元", esc(&external.provider)),
        ("前提にするバージョン", esc(&external.version)),
        ("仕様書のコピー", format!("<code>{}</code>", esc(&external.snapshot))),
        ("依存する機能", depending_features(given, &context.name)),
    ];
    add_written(&mut rows, "提供元の仕様書", link(&external.source));
    let fields = |names: &[crate::specification::domain::model::EventField]| names.iter().map(|field| field.name.as_str()).collect::<Vec<_>>().join("、");
    ContractCard {
        id: String::new(),
        name: if context.title.is_empty() { &context.name } else { &context.title }.clone(),
        kind: "照合している外部のシステム".into(),
        owner: external.provider.clone(),
        rows,
        items: external.uses.iter().map(|used| vec![used.name.clone(), format!("使う項目：{}", fields(&used.fields))]).collect(),
    }
}

/// 契約に依存すると書いた機能。
fn depending_features(given: &Materials, contract: &str) -> String {
    let features = given.spec.features.iter().map(|d| &d.value).filter(|f| f.status != "deprecated");
    let depending = features.filter(|f| f.requirements.iter().filter_map(|r| r.touches.as_ref()).any(|t| t.contracts.iter().any(|name| name == contract)));
    let names: Vec<String> = depending.map(|f| esc(&format!("{}（{}）", f.id, f.title))).collect();
    if names.is_empty() { "―（依存を書いた機能仕様はありません）".into() } else { names.join("、") }
}
