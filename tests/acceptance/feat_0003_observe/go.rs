//! Go の読み方。

use super::observing::{A_AND_B, field, project, see, telescope};

const GO_MOD: (&str, &str) = ("go.mod", "module example.com/s // c\n");

#[test]
fn ac_0003_22_go_depends() {
    let source = "package domain\n\nimport (\n\t\"fmt\"\n\tinf \"example.com/s/src/a/infra\"\n\t\"example.com/s/src/b/domain\"\n)\n\ntype O int\n";
    let o = see(
        "go",
        &[
            GO_MOD,
            ("src/a/domain/o.go", source),
            ("src/a/domain/o_test.go", "package domain\n\nimport \"testing\"\n"),
            ("src/a/infra/i.go", "package infra\n"),
            ("src/b/domain/p.go", "package domain\n"),
        ],
    );
    o.has("is_package", "subject name", "src/a/domain domain");
    o.expect("declares_type", "subject", &["src/a/domain.O"]);
    o.has("depends_on", "target to_layer source", "src/a/infra infrastructure src/a/domain/o.go:5");
    o.expect("imports_external", "target source", &["fmt src/a/domain/o.go:4"]);
}

#[test]
fn ac_0003_23_go_type_ref() {
    let a = "package domain\n\nimport (\n\t\"fmt\"\n\n\tpay \"example.com/s/src/b/domain\"\n)\n\nvar X pay.Money\nvar Y pay.Money\nvar Z = pay.Zero()\nvar _ = fmt.Sprint\n";
    let b = "package domain\n\nimport \"example.com/s/src/b/domain\"\n\nvar C domain.Card\n\nvar D = h.c.domain.Money\n";
    let p = "package domain\n\ntype Money int\ntype Card int\n\nfunc Zero() Money { return 0 }\n";
    let o = see("go", &[GO_MOD, ("src/a/domain/a.go", a), ("src/a/domain/b.go", b), ("src/b/domain/p.go", p)]);
    let want = ["src/b/domain.Money Money b src/a/domain/a.go:9", "src/b/domain.Card Card b src/a/domain/b.go:5"];
    o.expect("uses_type", "target type to_context source", &want);
}

#[test]
fn ac_0003_24_go_unread() {
    let o = see("go", &[GO_MOD, ("src/a/domain/bad.go", "package domain\nfunc {\n")]);
    o.expect_unobserved(&["src/a/domain/bad.go｜Go の構文として読めない"]);
    let o = see("go", &[("src/a/domain/x.go", "package domain\n\nimport \"fmt\"\n")]);
    o.expect_unobserved(&["Go の import の行き先｜go.mod が無く、リポジトリの中のパッケージを特定できない"]);
    o.expect("depends_on", "target", &[]);
    o.expect("imports_external", "target", &[]);
}

#[test]
fn ac_0003_25_go_test() {
    let inside = "package domain

// AC@0001-01-KEY と AC@0001-02
func TestO(t *testing.T) {}

func TestAC_0001_03_X(t *testing.T) {}

func Testac_0009_01(t *testing.T) {}

// AC@0009-02

func TestFar(t *testing.T) {}

func BenchmarkAC_0009_03(b *testing.B) {}

func TestIn(t *testing.T) {
	// AC@0009-04
	_ = \"AC@0009-05\"
}
";
    let outside = "package test\n\n// AC@0001-04\nfunc TestOut(t *testing.T) {}\n";
    let w = project(
        &field(&["lang: go, by: telescope"], A_AND_B),
        &[GO_MOD, ("src/a/domain/o_test.go", inside), ("test/x_test.go", outside)],
    );
    let want = ["AC@0001-01 TestO", "AC@0001-02 TestO", "AC@0001-03 TestAC_0001_03_X", "AC@0001-04 TestOut"];
    telescope(&w).expect("tested_by", "subject test", &want);
}
