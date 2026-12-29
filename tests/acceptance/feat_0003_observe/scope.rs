//! 検査範囲、コンテキストの対応、文字コード、テストの ID の読み取りの決まり。

use sdh::foundation::domain::path::match_path;

use super::observing::{A_AND_B, field, project, see, telescope};
use crate::support::Workspace;
use crate::support::spec_project::real_ids;

const NO_CONTEXT: &str = "コンテキストの対応が無い（field.yaml の code.contexts）";
/// Shift_JIS と EUC-JP の「class 注文 {}」。
const SHIFT_JIS: &[u8] = b"class \x92\x8d\x95\xb6 {}\n";
const EUC_JP: &[u8] = b"class \xc3\xed\xca\xb8 {}\n";

#[test]
fn ac_0003_01_glob() {
    for (pattern, path, want) in [
        ("src/**", "src/a/b.go", true),
        ("src/**", "src", true),
        ("src/**", "test/a.go", false),
        ("src/ordering/domain/**", "src/ordering/domainx/order.go", false),
        ("src/**/domain/*.go", "src/ordering/domain/order.go", true),
        ("src/**/domain/*.go", "src/domain/order.go", true),
        ("src/cobol/STL*.cbl", "src/cobol/STL001.cbl", true),
        ("src/cobol/STL*.cbl", "src/cobol/sub/STL001.cbl", false),
        ("src/[a-c].go", "src/b.go", true),
        ("src/[^a-c].go", "src/b.go", false),
        ("src/?.go", "src/ab.go", false),
        ("src/[a.go", "src/a.go", false),
    ] {
        let found = match_path(pattern, path);
        println!("実際: {pattern} と {path}={found}");
        assert_eq!(found, want, "{pattern} {path}");
    }
}

#[test]
fn ac_0003_02_walk() {
    let contexts = "\n    - { match: \"**\", context: a, layer: domain }";
    let field = field(&["lang: java, by: telescope"], contexts).replace("  readers:", "  exclude: [src/legacy/**]\n  readers:");
    let files = [
        (".hid/a.java", "class A {}"),
        ("src/.h/b.java", "class B {}"),
        ("spec/c.java", "class C {}"),
        ("src/.x.java", "class D {}"),
        ("src/spec/e.java", "class E {}"),
        ("src/legacy/f.java", "class F {}"),
    ];
    telescope(&project(&field, &files)).expect("declares_type", "name", &["D", "E"]);
}

/// 1 番目の対応が first だけを a に、2 番目が残りを b にする案件の field.yaml。
fn split_folder(lang: &str, first: &str) -> String {
    let contexts = format!(
        "\n    - {{ match: \"{first}\", context: a, layer: domain }}\n    - {{ match: \"src/a/domain/**\", context: b, layer: domain }}"
    );
    field(&[&format!("lang: {lang}, by: telescope")], &contexts)
}

#[test]
fn ac_0003_03_first() {
    let files = [("src/a/domain/X.java", "class X {}\n"), ("src/a/domain/Y.java", "class Y {}\n")];
    let o = telescope(&project(&split_folder("java", "src/a/domain/X.java"), &files));
    o.expect("declares_type", "name context layer", &["X a domain"]);
    o.expect_unobserved(&["src/a/domain/Y.java:1｜同じモジュール src/a/domain の中で、コンテキストか層の対応が違う"]);
}

#[test]
fn ac_0003_04_unmapped() {
    let field = field(&["lang: go, by: telescope", "lang: rust, by: telescope"], A_AND_B);
    let files = [("go.mod", "module x\n"), ("Cargo.toml", "[package]\nname = \"x\"\n"), ("src/c/z.go", "package c\n"), ("src/lib.rs", "")];
    let o = telescope(&project(&field, &files));
    o.expect_unobserved(&[&format!("src/c の Go のコード（1 ファイル）｜{NO_CONTEXT}"), &format!("src の rust のコード（1 ファイル）｜{NO_CONTEXT}")]);
    let more = [&files[..], &[("src/c/y.go", "package c\n")]].concat();
    let o = telescope(&project(&field, &more));
    assert!(o.unobserved().contains(&format!("src/c の Go のコード（2 ファイル）｜{NO_CONTEXT}")));
}

#[test]
fn ac_0003_15_none() {
    let none = "format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\ncode:\n  include: [\"src/**\", \"lib/**\"]\n";
    let o = telescope(&project(none, &[("src/x.java", "class X {}")]));
    o.expect_unobserved(&["コード（src/**・lib/**）｜読み方（field.yaml の code.readers）が決まっていない"]);
    let o = see("ruby", &[("src/x.rb", "class X; end")]);
    o.expect_unobserved(&["ruby のコード｜ruby のコード解析は、このバージョンの sdh（0.9.19）では未実装"]);
}

fn java_with_encoding(encoding: &str) -> Workspace {
    let reader = if encoding.is_empty() { "lang: java, by: telescope".into() } else { format!("lang: java, by: telescope, encoding: {encoding}") };
    project(&field(&[&reader], A_AND_B), &[])
}

#[test]
fn ac_0003_16_utf8() {
    let w = java_with_encoding("");
    w.write("src/a/domain/X.java", SHIFT_JIS).write("src/a/infra/B.java", b"\xef\xbb\xbfclass Y {}\n");
    let o = telescope(&w);
    o.expect_unobserved(&["src/a/domain/X.java｜文字コードを読めない（UTF-8 として読めない）"]);
    o.expect("declares_type", "name", &["Y"]);
    assert!(!o.output.stdout.contains("X.java"));
}

#[test]
fn ac_0003_17_japanese() {
    for (encoding, bytes) in [("shift_jis", SHIFT_JIS), ("euc-jp", EUC_JP)] {
        let w = java_with_encoding(encoding);
        w.write("src/a/domain/X.java", bytes);
        let o = telescope(&w);
        o.expect("declares_type", "name id", &["注文 F-c48e8a555b9f716a"]);
        o.expect_unobserved(&[]);
    }
}

/// 詳細の「文字コード」：shift_jis と euc-jp の読めないバイトは、U+FFFD に置き換えて読み続け、未観測にしない。
#[test]
fn unreadable_bytes_are_replaced() {
    for encoding in ["shift_jis", "euc-jp"] {
        let w = project(&field(&[&format!("lang: typescript, by: telescope, encoding: {encoding}")], A_AND_B), &[]);
        let [before, after] = ["it(\"AC@0001-01 x", "y\", () => {});\n"].map(|part| real_ids(part).into_bytes());
        w.write("src/a/domain/x.test.ts", [&before[..], b"\xff", &after].concat());
        w.write("src/a/domain/x.ts", b"// \xff\nclass After {}\n");
        let o = telescope(&w);
        o.expect("tested_by", "test", &["AC@0001-01 x\u{fffd}y"]);
        o.expect("declares_type", "name", &["After"]);
        o.expect_unobserved(&[]);
    }
}

/// 詳細の「文字コード」：Go の読み方は encoding を使わず、いつも UTF-8 で読む。
#[test]
fn go_is_always_utf8() {
    for encoding in ["shift_jis", "euc-jp"] {
        let reader = format!("lang: go, by: telescope, encoding: {encoding}");
        let o = telescope(&project(&field(&[&reader], A_AND_B), &[("go.mod", "module x\n"), ("src/a/domain/x.go", "package domain\n\ntype 注文 int\n")]));
        o.expect("declares_type", "name", &["注文"]);
        o.expect_unobserved(&[]);
    }
}

/// 詳細の「拡張子の比較」：大文字と小文字を区別しない。Go の .go だけは区別する。
#[test]
fn case_of_extensions() {
    let cargo = ("Cargo.toml", "[package]\nname = \"x\"\n");
    for (lang, names, content) in [
        ("java", &["X.JAVA", "X.Java"][..], "class X {}\n"),
        ("typescript", &["X.TS", "X.Tsx", "X.VUE"], ""),
        ("python", &["X.PY", "X.Py"], ""),
        ("rust", &["X.RS", "X.Rs"], ""),
        ("netcobol", &["X.CBL", "X.Cob", "X.COBOL"], "       PROGRAM-ID. X.\n"),
        ("cedar", &["X.CEDARSCHEMA", "X.CedarSchema"], "entity A;\n"),
    ] {
        for name in names {
            let units = see(lang, &[cargo, (&format!("src/a/domain/{name}"), content)]).list("is_unit", "source");
            assert_eq!(units, [format!("src/a/domain/{name}:1")], "{lang}");
        }
    }
    let go = |name: &str| see("go", &[("go.mod", "module x\n"), (&format!("src/a/domain/{name}"), "package domain\n")]);
    go("x.go").expect("is_package", "source", &["src/a/domain/x.go:1"]);
    for name in ["x.GO", "x.Go"] {
        let o = go(name);
        o.expect("is_package", "source", &[]);
        o.expect_unobserved(&[]);
    }
}

#[test]
fn ac_0003_18_unknown() {
    let w = java_with_encoding("latin1");
    w.write("src/a/domain/X.java", "class X {}\n");
    let o = telescope(&w);
    o.expect_unobserved(&["src/a/domain/X.java｜文字コードを読めない（文字コード \"latin1\" は読めない）"]);
    assert_eq!(o.rows.len(), 0);
}

#[test]
fn ac_0003_19_text() {
    let comment = "// AC@0001-01の確認 XAC@0009-01 AC@0001-02-key AC@009-01 AC@0001-03、AC@0001-03-K";
    let test = format!("package domain\n\n{comment}\nfunc TestA(t *testing.T) {{}}\n");
    let o = see("go", &[("go.mod", "module x\n"), ("src/a/domain/t_test.go", &test)]);
    o.expect("tested_by", "subject test", &["AC@0001-01 TestA", "AC@0001-02 TestA", "AC@0001-03 TestA"]);
}

#[test]
fn ac_0003_20_value() {
    let test = "package x;\n\nclass OrderTest {\n  // AC@0001-01-KEY\n  @Test\n  void places() {}\n}\n";
    let o = see("java", &[("src/a/domain/OrderTest.java", test)]);
    o.expect(
        "tested_by",
        "kind axis subject keys file lang test source",
        &["trace test AC@0001-01 file,lang,test src/a/domain/OrderTest.java java places src/a/domain/OrderTest.java:6"],
    );
}

#[test]
fn ac_0003_21_tests_read() {
    for (readers, want) in [
        (&["lang: go, by: telescope"][..], true),
        (&["lang: netcobol, by: telescope"], false),
        (&["lang: csharp, by: visual, extensions: [.cs]"], false),
        (&["lang: ruby, by: telescope"], false),
        (&["lang: cedar, by: telescope"], true),
        (&["lang: netcobol, by: telescope", "lang: go, by: telescope"], true),
    ] {
        let found = telescope(&project(&field(readers, A_AND_B), &[])).result.tests_read;
        println!("実際: {readers:?}={found}");
        assert_eq!(found, want, "{readers:?}");
    }
}

#[test]
fn ac_0003_59_go_first() {
    let files = [("go.mod", "module x\n"), ("src/a/domain/x.go", "package d\n"), ("src/a/domain/y.go", "package d\n\ntype Y int\n")];
    let o = telescope(&project(&split_folder("go", "src/a/domain/x.go"), &files));
    o.expect("is_package", "subject context", &["src/a/domain a"]);
    o.expect("declares_type", "name", &[]);
    o.expect_unobserved(&["src/a/domain/y.go｜同じパッケージ src/a/domain の中で、コンテキストか層の対応が違う"]);
}

#[test]
fn ac_0003_70_time_numbers_in_names() {
    let go = "package domain\n\nfunc TestAC_0X54G1A8_01_Show(t *testing.T) {}\n\nfunc TestAC_0x54g1a8_02_Show(t *testing.T) {}\n\nfunc TestAC_1234AB5C_03(t *testing.T) {}\n";
    let o = see("go", &[("go.mod", "module x\n"), ("src/a/domain/t_test.go", go)]);
    o.expect("tested_by", "subject", &["AC@0X54G1A8-01", "AC@1234AB5C-03"]);
    let rust = "#[test]\nfn ac_0x54g1a8_04_show() {}\n\n#[test]\nfn ac_1234ab5c_05() {}\n";
    see("rust", &[("src/a/domain/t.rs", rust)]).expect("tested_by", "subject", &["AC@0X54G1A8-04", "AC@1234AB5C-05"]);
    let java = "package x;\n\nclass T {\n  @Test\n  void AC_0X54g1a8_06_show() {}\n}\n";
    see("java", &[("src/a/domain/TTest.java", java)]).expect("tested_by", "subject", &["AC@0X54G1A8-06"]);
    see("python", &[("src/a/domain/test_t.py", "def test_ac_0x54g1a8_07():\n    pass\n")]).expect("tested_by", "subject", &["AC@0X54G1A8-07"]);
}

#[test]
fn ac_0003_71_time_numbers_in_texts() {
    let comment = "// AC@0X54G1A8-01-SHOWの確認 AC@0X54G1A8-02 AC@0x54g1a8-03 XAC@0X54G1A8-04 AC@0X54G1A8B-05 AC@0001READ-06 AC@0001-07";
    let test = format!("package domain\n\n{comment}\nfunc TestA(t *testing.T) {{}}\n");
    see("go", &[("go.mod", "module x\n"), ("src/a/domain/t_test.go", &test)]).expect("tested_by", "subject", &["AC@0001-07", "AC@0X54G1A8-01", "AC@0X54G1A8-02"]);
    see("typescript", &[("src/a/domain/t.test.ts", "it('AC@0X54G1A8-08 一覧', () => {});\n")]).expect("tested_by", "subject", &["AC@0X54G1A8-08"]);
}
