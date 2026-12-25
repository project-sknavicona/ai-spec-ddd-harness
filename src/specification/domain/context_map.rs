//! spec/strategic/ の context-map.yaml と glossary.yaml：コンテキスト・関係・変換・公開契約・用語。

use std::collections::BTreeMap;

use super::model::EventField;

/// context-map.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContextMap {
    pub format: String,
    pub name: String,
    pub purpose: String,
    pub background: String,
    pub contexts: Vec<Context>,
    pub relations: Vec<Relation>,
    pub public_contracts: Option<Vec<PublicContract>>,
}

spec_form!(ContextMap "contextmap" {
    format: Required, name: Optional, purpose: Optional, background: Optional, contexts: Required, relations: Optional,
    public_contracts: Optional,
});

/// コンテキスト。`external` があれば、検査範囲の外にある外部のシステム。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Context {
    pub name: String,
    pub title: String,
    pub status: String,
    pub role: String,
    pub layers: Vec<String>,
    pub external: Option<External>,
}

spec_form!(Context "context" { name: Required, title: Optional, status: Optional, role: Optional, layers: Optional, external: Optional });

/// 外部のシステムとの約束。仕様書のコピー（`snapshot`）を置き、前提にするバージョンとハッシュ値（`digest`）を書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct External {
    pub provider: String,
    pub version: String,
    pub snapshot: String,
    pub digest: String,
    pub source: String,
    pub uses: Vec<ExternalUse>,
}

spec_form!(External "external" {
    provider: Required, version: Required, snapshot: Required, digest: Required, source: Optional, uses: Optional,
});

/// 外部のシステムの、使っている操作・イベント。`type` は、翻訳する層で項目を受け渡すコードの型の名前。
/// `version` は、コピーがほかの案件の model.yaml のとき、前提にするイベントのバージョン。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExternalUse {
    pub name: String,
    pub r#type: String,
    pub version: Option<i64>,
    pub fields: Vec<EventField>,
}

spec_form!(ExternalUse "externaluse" { name: Required, r#type as "type": Optional, version: Optional, fields: Optional });

/// コンテキストの関係。値は upstream から downstream へ渡る。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Relation {
    pub id: String,
    pub upstream: String,
    pub downstream: String,
    pub pattern: String,
    pub carries: Vec<String>,
    pub translations: Vec<Translation>,
    pub status: String,
    pub rationale: String,
}

spec_form!(Relation "relation" {
    id: Required, upstream: Required, downstream: Required, pattern: Required, carries: Optional, translations: Optional,
    status: Optional, rationale: Optional,
});

/// 関係を通る値の変換。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Translation {
    pub id: String,
    pub value: String,
    pub source: String,
    pub from: BTreeMap<String, String>,
    pub to: BTreeMap<String, String>,
    pub rationale: String,
    pub basis: Vec<Basis>,
}

spec_form!(Translation "translation" {
    id: Required, value: Required, source: Required, from: Required, to: Required, rationale: Rationale, basis: Optional,
});

/// 根拠：理由の拠りどころになる、仕様の外の文書（法令・契約・規格・内部の規則）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Basis {
    pub kind: String,
    pub r#ref: String,
}

spec_form!(Basis "basis" { kind: Required, r#ref as "ref": Required });

/// 外部に公開しているもの。空の一覧（`[]`）は、公開しているものが無いという明記。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublicContract {
    pub name: String,
    pub kind: String,
    pub contexts: Vec<String>,
    pub items: Vec<PublicItem>,
    pub document: String,
}

spec_form!(PublicContract "publiccontract" { name: Required, kind: Required, contexts: Optional, items: Required, document: Optional });

/// 公開しているものの 1 つ。`data` はやり取りするデータの型と内容、`change_risk` は変えたときに使う側で起きること。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublicItem {
    pub name: String,
    pub description: String,
    pub data: String,
    pub change_risk: String,
}

spec_form!(PublicItem "publicitem" { name: Required, description: Required, data: Required, change_risk: Required });

/// glossary.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Glossary {
    pub format: String,
    pub terms: Vec<Term>,
}

spec_form!(Glossary "glossary" { format: Required, terms: Optional });

/// 用語。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Term {
    pub term: String,
    pub code_name: String,
    pub meanings: Vec<Meaning>,
}

spec_form!(Term "term" { term: Required, code_name: Optional, meanings: Optional });

/// コンテキストごとの、用語の意味。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meaning {
    pub context: String,
    pub definition: String,
}

spec_form!(Meaning "meaning" { context: Required, definition: Required });
