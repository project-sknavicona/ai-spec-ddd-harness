//! コードのある例の案件。一時フォルダーに書き出し、仕様・コード解析・目視を観測して判定する。

use std::path::Path;

use sdh::observation::domain::source_digest::SourceDigest;
use sdh::specification::application::load::load;
use sdh::verdict::domain::report::Report;
use sdh::verdict::presentation::report_text;

use super::confirming::collector;
use super::judging::{input_on_disk, judged};
use super::spec_project::SpecProject;

pub const FIELD_FILE: &str = "spec/field.yaml";
pub const MAP_FILE: &str = "spec/strategic/context-map.yaml";
/// コンテキストの src/<名前>/<層>/ に対応させる層。
const LAYERS: [&str; 3] = ["domain", "application", "infrastructure"];

/// コードの案件。contexts はコンテキスト 1 つの内容（`name: a` か `name: a, role: orbital`）、relations は関係 1 つの内容。
/// コードは src/<コンテキスト>/<層>/ に置く。Go のモジュールの名前は m。関係は、コンテキストの後の行に 1 つずつ書く。
pub fn code_project(laws: &str, langs: &[&str], contexts: &[&str], relations: &[&str]) -> SpecProject {
    let names: Vec<&str> = contexts.iter().map(|c| c.trim_start_matches("name: ").split(',').next().unwrap()).collect();
    let readers: String = langs.iter().map(|lang| format!("    - {{ lang: {lang}, by: telescope }}\n")).collect();
    let place = |context: &&str| LAYERS.map(|layer| format!("    - {{ match: \"src/{context}/{layer}/**\", context: {context}, layer: {layer} }}\n")).concat();
    let places: String = names.iter().map(place).collect();
    let field = format!(
        "format: sdh/field@1\ncontexts: [{}]\nlaws: {laws}\ncode:\n  include: [src/**]\n  readers:\n{readers}  contexts:\n{places}",
        names.join(", ")
    );
    let listed: String = contexts.iter().map(|c| format!("  - {{ {c} }}\n")).collect();
    let related: String = relations.iter().map(|r| format!("  - {{ {r}, pattern: customer-supplier }}\n")).collect();
    let related = if related.is_empty() { related } else { format!("relations:\n{related}") };
    SpecProject::new()
        .with(FIELD_FILE, &field)
        .with(MAP_FILE, &format!("format: sdh/context-map@1\ncontexts:\n{listed}{related}"))
        .with("go.mod", "module m\n\ngo 1.22\n")
}

/// Go のファイル。import は 3 行目から 1 行に 1 つ。src/ で始まるものは、同じモジュールのパッケージにする。
pub fn go(package: &str, imports: &[&str], body: &str) -> String {
    let path = |import: &str| if import.starts_with("src/") { format!("m/{import}") } else { import.to_string() };
    let imports: String = imports.iter().map(|import| format!("import \"{}\"\n", path(import))).collect();
    format!("package {package}\n\n{imports}{body}")
}

/// 受入基準の番号（`0001_01_One` の形）を名前に持つ、Go のテスト。1 つが 1 行で、3 行目から始まる。
pub fn go_tests(package: &str, numbers: &[&str]) -> String {
    let tests: String = numbers.iter().map(|number| format!("func {}_{number}(t *testing.T) {{}}\n", concat!("Test", "AC"))).collect();
    format!("package {package}\n\n{tests}")
}

/// フォルダーに書き出して判定する。
pub fn judged_on_disk(project: &SpecProject) -> Report {
    judged(&input_on_disk(project.on_disk().path()))
}

/// 目視 1 行。value は JSON の値、digest は今のファイルの内容から求めたもの。
pub fn visual_line(subject: &str, predicate: &str, value: &str, source: &str, content: &str) -> String {
    let digest = SourceDigest::of(content.as_bytes());
    format!(
        r#"{{"kind":"relation","axis":"dependency","subject":"{subject}","predicate":"{predicate}","content":{{"value":{value},"evidence":{{"origin":"visual","source":"{source}","digest":"{}"}}}}}}"#,
        digest.as_str()
    ) + "\n"
}

/// git のコミット reference を基点にして判定する。`sdh check --base` が使う処理（OneCollector）をそのまま呼ぶ。
pub fn judged_against(root: &Path, reference: &str, new_only: bool) -> Report {
    let collector = collector();
    let base = collector.judged_baseline(root, reference, None).expect("基点を取り出せません");
    let loaded = load(root).unwrap_or_else(|_| panic!("{} に spec/ がありません", root.display()));
    let report = collector.compared(&loaded, None, base);
    let report = if new_only { report.new_only() } else { report };
    println!("実際: 結果={}", report_text::text(&report));
    println!("実際: 比較={:?}", report.comparison);
    report
}
