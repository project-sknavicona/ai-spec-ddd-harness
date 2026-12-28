//! spec/field.yaml：検査範囲（検査するコンテキスト・コード・法則と、検査しないもの）。

use super::environment::EnvironmentContract;
use super::flow::FlowSearch;

/// spec/field.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Field {
    pub format: String,
    pub contexts: Vec<String>,
    pub laws: Vec<String>,
    pub flows: Vec<String>,
    pub code: Option<FieldCode>,
    pub out_of_field: Vec<OutOfField>,
    pub external_contracts: Option<Vec<ExternalContract>>,
    /// 環境契約の結果を古いとみなす日数の、案件全体の値
    pub environment_max_age_days: Option<i64>,
    pub environment_contracts: Option<Vec<EnvironmentContract>>,
    pub search: Option<FlowSearch>,
}

spec_form!(Field "field" {
    format: Required, contexts: Required, laws: Optional, flows: Optional, code: Optional, out_of_field: Optional,
    external_contracts: Optional, environment_max_age_days: Optional, environment_contracts: Optional, search: Optional,
});

/// 検査するコードの範囲と、読み方。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldCode {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub readers: Vec<Reader>,
    pub contexts: Vec<CodeContext>,
    pub names: Vec<NamingRule>,
}

spec_form!(FieldCode "fieldcode" { include: Optional, exclude: Optional, readers: Optional, contexts: Optional, names: Optional });

/// 言語ごとの読み方。`by` は telescope（コード解析）か visual（AI の目視）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reader {
    pub lang: String,
    pub by: String,
    pub encoding: String,
    pub tsconfig: String,
    pub format: String,
    pub copybook_paths: Vec<String>,
    pub extensions: Vec<String>,
}

spec_form!(Reader "reader" {
    lang: Required, by: Required, encoding: Optional, tsconfig: Optional, format: Optional, copybook_paths: Optional,
    extensions: Optional,
});

/// コードの場所と、コンテキスト・層の対応。最初に当てはまったものを使う。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CodeContext {
    pub r#match: String,
    pub context: String,
    pub layer: String,
}

spec_form!(CodeContext "codecontext" { r#match as "match": Required, context: Required, layer: Required });

/// 仕様の要素の名前と、コードの型の名前の対応の決まり。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NamingRule {
    pub lang: String,
    pub aggregate: String,
    pub value_object: String,
    pub program: String,
}

spec_form!(NamingRule "namingrule" { lang: Required, aggregate: Optional, value_object: Optional, program: Optional });

/// 検査しないものと、その理由。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutOfField {
    pub item: String,
    pub reason: String,
}

spec_form!(OutOfField "outoffield" { item: Required, reason: Required });

/// 使っている外部の公開契約のうち、仕様書のコピーを置かないもの（クラウドの API・OS の機能など）。
/// 空の一覧（`[]`）は、使っているものが無いという明記。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExternalContract {
    pub name: String,
    pub kind: String,
    pub provider: String,
    pub version: String,
    pub contexts: Vec<String>,
    pub items: Vec<ContractItem>,
    pub check: String,
    pub document: String,
}

spec_form!(ExternalContract "externalcontract" {
    name: Required, kind: Required, provider: Required, version: Optional, contexts: Optional, items: Required, check: Optional,
    document: Optional,
});

/// 使っている外部のものの 1 つ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContractItem {
    pub name: String,
    pub description: String,
}

spec_form!(ContractItem "contractitem" { name: Required, description: Required });
