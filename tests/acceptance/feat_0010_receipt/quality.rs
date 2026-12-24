//! カバレッジと静的解析の結果の読み取り。

use sdh::attestation::domain::coverage::Coverage;
use sdh::attestation::domain::lint::Lint;
use sdh::attestation::domain::project_paths::ProjectPaths;

use super::project::ReceiptProject;

fn paths() -> ProjectPaths {
    ProjectPaths { roots: vec!["/r".into()], go_module: "example.com/m".into() }
}

/// カバレッジを「形式 単位 ファイル=通った数/全体の数 …」にする。
fn shown(coverage: &Coverage) -> String {
    let files = coverage.files.iter().map(|(file, c)| format!(" {file}={}/{}", c.hit, c.total)).collect::<String>();
    let text = format!("{} {}{files}", coverage.format, coverage.unit);
    println!("実際: {text}");
    text
}

const LCOV: &str = "SF:./src/a.ts\nLF:10\nLH:7\nend_of_record\nSF:file:///r/src/b.ts\nLF:1\nLH:1\nend_of_record\n";
const COBERTURA: &str = r#"<coverage line-rate="0.5"><class name="x" filename="src/x.py"><lines><line number="1" hits="1"/><line number="2" hits="0"/></lines></class></coverage>"#;

#[test]
fn ac_0010_23_four_coverage_formats() {
    let go = "mode: set\nexample.com/m/a/x.go:1.1,2.2 3 1\nexample.com/m/a/x.go:3.1,4.2 2 0\nexample.com/m/a/x.go:3.1,4.2 2 1\nexample.com/m/b/y.go:1.1,2.2 5 0\n";
    let jacoco = r#"<report name="r"><package name="com/a"><sourcefile name="X.java"><counter type="LINE" missed="3" covered="7"/></sourcefile></package></report>"#;
    let read = |text: &str| Coverage::read(&paths(), text).unwrap();
    assert_eq!(shown(&read(go)), "go-coverprofile statements a/x.go=5/5 b/y.go=0/5");
    let total = read(go).total();
    println!("実際: 合計={}/{}", total.hit, total.total);
    assert_eq!((total.hit, total.total), (5, 10));
    assert_eq!(shown(&read(LCOV)), "lcov lines src/a.ts=7/10 src/b.ts=1/1");
    assert_eq!(shown(&read(COBERTURA)), "cobertura lines src/x.py=1/2");
    assert_eq!(shown(&read(jacoco)), "jacoco lines com/a/X.java=7/10");
}

#[test]
fn ac_0010_24_missing_coverage_file_is_only_a_warning() {
    let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", "TestA", "a_test.go");
    let output = p.attest_output(&["--coverage", "none.out"], "{\"Action\":\"pass\",\"Test\":\"TestA\"}\n");
    assert_eq!(output.code, 0);
    assert!(output.stderr.lines().any(|line| line.starts_with("カバレッジ none.out を読めません：")));
    assert!(!p.receipt_text().contains("\"coverage\""));
}

/// 静的解析の指摘を「ツール ルール 重さ ファイル:行」にする。
fn findings(text: &str) -> Vec<String> {
    let lint = Lint::read(&paths(), text).unwrap();
    let found: Vec<String> = lint.findings.iter().map(|f| format!("{} {} {} {}:{}", f.tool, f.rule, f.level, f.file, f.line)).collect();
    println!("実際: tools={:?} findings={found:?}", lint.tools);
    found
}

fn sarif(level: &str) -> String {
    format!(
        r#"{{"runs":[{{"tool":{{"driver":{{"name":"golangci-lint"}}}},"results":[{{"ruleId":"errcheck",{level}"message":{{"text":"m"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"a/x.go"}},"region":{{"startLine":7}}}}}}]}}]}}]}}"#
    )
}

fn eslint(severity: u8) -> String {
    format!(r#"[{{"filePath":"/r/src/a.ts","messages":[{{"ruleId":"no-unused-vars","severity":{severity},"message":"m","line":3}}]}}]"#)
}

fn clippy(level: &str) -> String {
    let located = format!(
        r#"{{"reason":"compiler-message","message":{{"level":"{level}","message":"m","code":{{"code":"clippy::needless_return"}},"spans":[{{"file_name":"src/a.rs","line_start":4,"is_primary":true}}]}}}}"#
    );
    located + "\n" + r#"{"reason":"compiler-message","message":{"level":"warning","message":"1 warning emitted","code":null,"spans":[]}}"# + "\n"
}

#[test]
fn ac_0010_25_four_lint_formats() {
    let vet = "# example.com/m/a\n{\n\t\"example.com/m/a\": {\n\t\t\"printf\": [\n\t\t\t{\n\t\t\t\t\"posn\": \"/r/a/x.go:12:3\",\n\t\t\t\t\"message\": \"m\"\n\t\t\t}\n\t\t]\n\t}\n}\n";
    assert_eq!(findings(&sarif(r#""level":"error","#)), ["golangci-lint errcheck error a/x.go:7"]);
    assert_eq!(findings(vet), ["go vet printf warning a/x.go:12"]);
    assert_eq!(findings(&clippy("warning")), ["clippy clippy::needless_return warning src/a.rs:4"]);
    assert_eq!(findings(&eslint(2)), ["eslint no-unused-vars error src/a.ts:3"]);
    assert_eq!(findings(&sarif("")), ["golangci-lint errcheck warning a/x.go:7"]);
    assert_eq!(findings(&eslint(1)), ["eslint no-unused-vars warning src/a.ts:3"]);
    assert!(findings(&clippy("note")).is_empty());
    let clean = Lint::read(&paths(), "[]").unwrap();
    println!("実際: {clean:?}");
    assert_eq!((clean.tools, clean.findings.len()), (vec!["eslint".to_string()], 0));
}

#[test]
fn ac_0010_26_clean_and_unreadable_lint_files() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.write("vet.json", "# example.com/m/a\n");
    p.write("go.mod", "module example.com/m\n");
    let clean = p.attest(&["--lint", "vet.json", "--", "true"]);
    let lint = p.receipt().lint.unwrap();
    assert_eq!((clean.code, lint.tools, lint.findings.len()), (0, vec!["go vet".to_string()], 0));
    let unreadable = p.attest(&["--lint", "go.mod", "--", "true"]);
    assert_eq!((unreadable.code, p.receipt().lint), (0, None));
    assert!(unreadable.stderr.lines().any(|line| line.starts_with("静的解析の結果 go.mod を読めません：")));
}

#[test]
fn ac_0010_43_merges_two_coverage_files() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.write("cov", "mode: set\na/x.go:1.1,2.2 3 1\n");
    p.write("lcov", "SF:src/x.py\nLF:10\nLH:7\nend_of_record\n");
    p.write("cob", COBERTURA);
    let merged = |files: [&str; 2]| {
        p.attest(&["--coverage", files[0], "--coverage", files[1], "--", "true"]);
        shown(&p.receipt().coverage.unwrap())
    };
    assert_eq!(merged(["cov", "lcov"]), "go-coverprofile+lcov statements+lines a/x.go=3/3 src/x.py=7/10");
    assert_eq!(merged(["lcov", "cob"]), "lcov+cobertura lines src/x.py=8/12");
}

#[test]
fn ac_0010_40_clean_clippy_is_read_as_go_vet() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.write(
        "c.json",
        "{\"reason\":\"compiler-artifact\",\"target\":{\"kind\":[\"lib\"],\"crate_types\":[\"lib\"]}}\n{\"reason\":\"build-finished\",\"success\":true}\n",
    );
    let output = p.attest(&["--lint", "c.json", "--", "true"]);
    let lint = p.receipt().lint.expect("静的解析の結果がありません");
    println!("実際: {lint:?} {:?}", output.stdout);
    assert_eq!(lint.tools, ["go vet"]);
    assert!(output.stdout.contains("  静的解析：go vet。指摘 2 件"));
    let got: Vec<(&str, &str, i64)> = lint.findings.iter().map(|f| (f.rule.as_str(), f.file.as_str(), f.line as i64)).collect();
    assert_eq!(got, [("kind", "", 0), ("crate_types", "", 0)]);
}
