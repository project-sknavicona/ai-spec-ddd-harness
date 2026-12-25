//! Java の読み方。

use super::observing::see;

#[test]
fn ac_0003_26_java_depends() {
    let source = r#"package x.domain;
import java.util.List;
import static x.infra.Dao.save;
import x.b.*;
/* import x.infra.No2; */
class Order {
  String s = "import x.infra.No;";
}
enum K { A }
@interface Ann {}
"#;
    let o = see(
        "java",
        &[
            ("src/a/domain/Order.java", source),
            ("src/a/infra/Dao.java", "package x.infra;\nclass Dao {}\n"),
            ("src/b/domain/Y.java", "package x.b;\nrecord Y(int n) {}\n"),
        ],
    );
    o.has("is_unit", "subject name", "src/a/domain x.domain");
    o.expect("declares_type", "subject", &["src/a/domain.Order", "src/a/domain.K", "src/a/infra.Dao", "src/b/domain.Y"]);
    let want = ["src/a/domain src/a/infra src/a/domain/Order.java:3", "src/a/domain src/b/domain src/a/domain/Order.java:4"];
    o.expect("depends_on", "subject target source", &want);

    // 文字列とコメントの中の import が、ほかから import していない実在の型を指す案件
    let source = r#"package x.domain;
import x.infra.Dao;
// import x.line.InLine;
/*
import x.block.InBlock;
*/
class Order {
  String s = "import x.text.InText;";
}
"#;
    let files = [
        ("src/a/domain/Order.java", source),
        ("src/a/infra/Dao.java", "package x.infra;\nclass Dao {}\n"),
        ("src/b/domain/line/InLine.java", "package x.line;\nclass InLine {}\n"),
        ("src/b/domain/block/InBlock.java", "package x.block;\nclass InBlock {}\n"),
        ("src/b/domain/text/InText.java", "package x.text;\nclass InText {}\n"),
    ];
    see("java", &files).expect("depends_on", "subject target source", &["src/a/domain src/a/infra src/a/domain/Order.java:2"]);
}

#[test]
fn ac_0003_27_java_super() {
    let o = see(
        "java",
        &[
            ("src/a/domain/P.java", "class P extends x.infra.Base<Integer> implements java.io.Serializable {}\n"),
            ("src/a/infra/Base.java", "package x.infra;\nclass Base<T> {}\n"),
        ],
    );
    o.expect("depends_on", "subject target", &["src/a/domain src/a/infra"]);
}

#[test]
fn ac_0003_28_java_dynamic() {
    let want = |found: &str| {
        format!("src/a/domain/Order.java の実行時の結び付き｜リフレクションや DI（{found}）で、接続するモジュールがソースから決まらない")
    };
    let both = "class Order {\n  @Autowired Dao dao;\n  void f() { Class.forName(\"x\"); }\n}\n";
    see("java", &[("src/a/domain/Order.java", both)]).expect_unobserved(&[&want("@Autowired・Class.forName")]);
    for annotation in ["@Autowired", "@Inject", "@Resource"] {
        let source = format!("class Order {{\n  {annotation} Dao dao;\n}}\n");
        see("java", &[("src/a/domain/Order.java", &source)]).expect_unobserved(&[&want(annotation)]);
    }
}

#[test]
fn ac_0003_29_java_test() {
    let source = r#"class OrderTest {
  // AC@0001-01
  @Test
  void places() {}

  @org.junit.jupiter.api.Test
  @DisplayName("AC@0001-02 と AC@0001-03")
  void rounds() {}

  @ParameterizedTest
  void ac_0001_04_param(int n) {}

  @RepeatedTest(3)
  void AC0001_05() {} // AC@0009-01

  void helper_ac_0009_02() {}

  @Test
  void next() {}
}
"#;
    let o = see("java", &[("src/a/domain/OrderTest.java", source)]);
    let want =
        ["AC@0001-01 places", "AC@0001-02 rounds", "AC@0001-03 rounds", "AC@0001-04 ac_0001_04_param", "AC@0001-05 AC0001_05"];
    o.expect("tested_by", "subject test", &want);

    let test = "class X {\n  // AC@0001-01\n  @Test\n  void t() {}\n}\n";
    let files = ["src/test/X.java", "lib/XTest.java", "lib/XTests.java", "lib/XIT.java", "lib/X.java", "lib/TestX.java"].map(|f| (f, test));
    see("java", &files).expect("tested_by", "file", &["src/test/X.java", "lib/XTest.java", "lib/XTests.java", "lib/XIT.java"]);
}
