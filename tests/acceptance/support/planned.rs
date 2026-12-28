//! まだ無い名前を仕様に先に書いた案件（POL-0510-PLANNED-NAME）。

use std::path::Path;

use sdh::specification::application::load::load;
use sdh::verdict::domain::report::Report;
use sdh::verdict::presentation::report_text;

use super::confirming::{Confirming, collector};
use super::spec_project::SpecProject;

pub const FIELD: &str = "spec/field.yaml";
pub const MAP: &str = "spec/strategic/context-map.yaml";
pub const GLOSSARY: &str = "spec/strategic/glossary.yaml";
pub const ORDERING_MODEL: &str = "spec/contexts/ordering/model.yaml";
pub const CODE: &str = "src/ordering/domain/order.go";

const TYPE_WANTED: &str = "まだ無い名前なので保留した（機能仕様の確認が有効になると、エラーになる）。これから作る名前か、書き間違いか、消したり変えたりした名前かは区別できない";
const VALUE_WANTED: &str = "まだ無い名前なので保留した（戦略設計の審査が有効になると、エラーになる）。これから作る名前か、書き間違いか、消したり変えたりした名前かは区別できない";

/// コンテキスト ordering のコードに型 Order だけがあり、まだ無い名前の無い案件。機能仕様は受入基準 0001-01 を持つ。
pub fn ordering() -> SpecProject {
    SpecProject::new()
        .with(
            FIELD,
            "format: sdh/field@1\ncontexts: [ordering, billing]\nlaws: [MODEL-CODE-NAME, GLOSSARY-CODE-NAME]\nexternal_contracts: []\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n  contexts:\n    - { match: \"src/ordering/domain/**\", context: ordering, layer: domain }\nenvironment_contracts: []\n",
        )
        .with(
            MAP,
            "format: sdh/context-map@1\ncontexts:\n  - name: ordering\n  - name: billing\nrelations:\n  - id: REL-0001\n    upstream: ordering\n    downstream: billing\n    pattern: customer-supplier\n    rationale: r\n    carries: []\n",
        )
        .with(GLOSSARY, "format: sdh/glossary@1\nterms:\n  - term: 注文\n    code_name: Order\n    meanings: [{ context: ordering, definition: d }]\n")
        .with(ORDERING_MODEL, "format: sdh/model@1\ncontext: ordering\naggregates:\n  - { name: Order, root: Order }\n")
        .with("go.mod", "module m\n\ngo 1.22\n")
        .with(CODE, "package domain\n\ntype Order struct{}\n")
        .with("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\ntitle: t\nas: a\nwant: w\nso_that: s\n")
        .with("spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: t\nsource: 窓口\n")
        .touching("{ context: ordering, elements: [Order] }")
}

/// 関係の carries に、どのモデルにも無い値オブジェクト CustomerId を書く。
pub fn with_customer_id(p: SpecProject) -> SpecProject {
    p.replacing(MAP, "carries: []", "carries: [CustomerId]")
}

/// ordering のモデルに、コードに無い集約 Coupon を書く。
pub fn with_coupon(p: SpecProject) -> SpecProject {
    p.replacing(ORDERING_MODEL, "root: Order }\n", "root: Order }\n  - { name: Coupon, root: Coupon }\n")
}

/// 用語集に、コードに無い code_name の Purchase を書く。
pub fn with_purchase(p: SpecProject) -> SpecProject {
    p.replacing(GLOSSARY, "terms:\n", &format!("terms:\n{PURCHASE}"))
}

pub const PURCHASE: &str = "  - term: 購入\n    code_name: Purchase\n    meanings: [{ context: ordering, definition: d }]\n";

/// 記録も含めて、今のフォルダーを判定する。
pub fn report_of(root: &Path) -> Report {
    let report = collector().judged(&load(root).unwrap_or_else(|_| panic!("spec/ がありません")), None).report;
    println!("実際: 判定={}", report_text::text(&report));
    println!("実際: 保留={:?}", deferred(&report));
    report
}

/// まだ無い名前のエラー。「位置 メッセージ（法則）」の形。
pub fn missing(report: &Report) -> Vec<String> {
    let laws = ["MODEL-CODE-NAME", "GLOSSARY-CODE-NAME"];
    let is_missing = |law: &str, message: &str| laws.contains(&law) || message.starts_with("値オブジェクト ");
    let found = report.findings.iter().filter(|f| is_missing(&f.law, &f.message));
    found.map(|f| format!("{} {}（{}）", f.trace[0], f.message, f.law)).collect()
}

/// 保留した指摘の未観測。「位置 メッセージ（法則）」の形。理由が、決めた文と違うものは落とす。
pub fn deferred(report: &Report) -> Vec<String> {
    let is_deferred = |u: &&sdh::observation::domain::unobserved::Unobserved| u.reason == if u.what.ends_with("（SPEC-ID）") { VALUE_WANTED } else { TYPE_WANTED };
    report.unobserved.iter().filter(is_deferred).map(|u| u.what.clone()).collect()
}

/// すべての工程（検証を除く）を確認した記録を用意する。
pub fn confirm_to_feature(c: &Confirming) {
    c.confirmed(&["field", "strategy", "model", "feature"]);
}
