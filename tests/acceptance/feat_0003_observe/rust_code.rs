//! Rust の読み方。

use super::observing::{field, project, see, telescope};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop-app\"\n");

#[test]
fn ac_0003_38_rs_depends() {
    let source = r#"use crate::a::infra::db::{self, Db};
use std::io;
use other_crate::Z;
macro_rules! m {
    () => { crate::b::domain::x::f() };
}
pub struct O;
#[cfg(feature = "x")]
struct Feat;
fn g() {
    struct Loc;
    crate::b::domain::p::g()
}
"#;
    let o = see(
        "rust",
        &[
            CARGO,
            ("src/lib.rs", ""),
            ("src/a/domain/o.rs", source),
            ("src/a/infra/db.rs", ""),
            ("src/b/domain/x.rs", ""),
            ("src/b/domain/p.rs", ""),
        ],
    );
    o.has("is_unit", "subject name", "src/a/domain/o.rs shop_app::a::domain::o");
    o.expect("depends_on", "subject target via", &[
        "src/a/domain/o.rs src/a/infra/db.rs use",
        "src/a/domain/o.rs src/b/domain/x.rs path",
        "src/a/domain/o.rs src/b/domain/p.rs path",
    ]);
    o.has("depends_on", "target source", "src/a/infra/db.rs src/a/domain/o.rs:1");
    o.expect("declares_type", "name", &["O", "Feat"]);
}

#[test]
fn ac_0003_39_rs_crate() {
    let user = "use shop_app::ordering::domain::Order;\nfn main() {}\n";
    let files = [
        CARGO,
        ("src/lib.rs", "mod ordering;\n"),
        ("src/ordering/domain.rs", "use super::super::infra;\npub struct Order;\n"),
        ("src/main.rs", user),
        ("tests/api.rs", user),
        ("src/infra/mod.rs", ""),
    ];
    let field = field(&["lang: rust, by: telescope"], "\n    - { match: \"**\", context: a, layer: domain }");
    let want = ["src/main.rs src/ordering/domain.rs use", "src/ordering/domain.rs src/infra/mod.rs use"];
    telescope(&project(&field, &files)).expect("depends_on", "subject target via", &want);

    // mod ordering; の行き先のファイルがあっても、mod の宣言は依存にしない
    let o = telescope(&project(&field, &[&files[..], &[("src/ordering/mod.rs", "pub mod domain;\n")]].concat()));
    assert!(!o.list("depends_on", "subject").contains(&"src/lib.rs".to_string()));
    o.expect("depends_on", "subject target via", &want);
}

#[test]
fn ac_0003_40_rs_test_code() {
    let used = "use crate::b::domain::p;\n";
    let o_rs = format!("#[cfg(test)]\nmod tests {{\n    {used}    struct TestOnly;\n}}\n#[cfg(test)]\nmod extra;\n");
    let inner = format!("#![cfg(test)]\n{used}");
    let n = format!("#[cfg(not(test))]\nmod m {{\n    {used}}}\n");
    let o = see(
        "rust",
        &[
            CARGO,
            ("src/lib.rs", ""),
            ("src/a/domain/o.rs", &o_rs),
            ("src/a/domain/o/extra.rs", used),
            ("src/a/domain/tests.rs", used),
            ("src/a/domain/tests/h.rs", used),
            ("src/a/domain/i.rs", &inner),
            ("src/a/domain/n.rs", &n),
            ("src/b/domain/p.rs", ""),
        ],
    );
    o.expect("depends_on", "subject target", &["src/a/domain/n.rs src/b/domain/p.rs"]);
    o.expect("declares_type", "name", &[]);
}

#[test]
fn ac_0003_41_rs_unread() {
    let source = "\n\n\n\n\n\n#[path = \"other.rs\"]\nmod b;\nmod gone;\n";
    let o = see("rust", &[CARGO, ("src/a/domain/o.rs", source), ("src/a/domain/other.rs", "")]);
    let found = o.unobserved();
    assert!(found.contains(&"src/a/domain/o.rs:9 の mod gone｜読み込む先のファイルが検査範囲に無い".to_string()));
    assert!(!found.iter().any(|u| u.contains("mod b")));
    let found = see("rust", &[("src/a/domain/a.rs", "use crate::c::D;\n")]).unobserved();
    assert!(found.contains(&"src/a/domain/a.rs の crate:: のパス｜Cargo.toml が無く、クレートの根を特定できない".to_string()));
}

#[test]
fn ac_0003_42_rs_test() {
    let source = r#"#[cfg(test)]
mod tests {
    // AC@0001-01-KEY
    #[test]
    fn t1() {}

    #[tokio::test(flavor = "x")]
    async fn ac_0001_02_y() {
        let _ = "AC@0001-03";
        // AC@0001-04
    }

    fn helper() {} // AC@0009-01

    #[rstest]
    fn ac_0009_02() {}
}
"#;
    let api = "/// AC@0001-05\n#[test]\nfn api() {}\n";
    let o = see("rust", &[CARGO, ("src/lib.rs", ""), ("src/a/domain/o.rs", source), ("tests/api.rs", api)]);
    let tests = "a::domain::o::tests";
    let mut want = vec![format!("AC@0001-01 {tests}::t1"), "AC@0001-05 api".to_string()];
    want.extend(["02", "03", "04"].map(|n| format!("AC@0001-{n} {tests}::ac_0001_02_y")));
    o.expect("tested_by", "subject test", &want.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn ac_0003_63_rs_tools() {
    let o = see("rust", &[CARGO, ("src/lib.rs", ""), ("tools/x.rs", "// AC@0001-01\n#[test]\nfn t() {}\n")]);
    o.expect("tested_by", "subject file test", &["AC@0001-01 tools/x.rs t"]);
    let want = "tools の rust のコード（1 ファイル）｜コンテキストの対応が無い（field.yaml の code.contexts）";
    assert!(o.unobserved().contains(&want.to_string()));
}
