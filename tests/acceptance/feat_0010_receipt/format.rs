//! 受領証の JSON と、標準出力の要約。

use sdh::attestation::domain::receipt_json;
use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;

use super::project::{ReceiptProject, receipt_of};
use crate::support::Output;
use crate::support::spec_project::real_ids;

/// 受入基準が 3 件あり、1 件目に合格したテスト、2 件目にスキップしたテストが結び付いた案件で、sdh attest を実行する。
fn attested() -> (ReceiptProject, Output) {
    let p = ReceiptProject::new(&["AC@0001-01-ONE", "AC@0001-02", "AC@0001-03"])
        .link("AC@0001-01", "TestO", "o_test.go")
        .link("AC@0001-02", "TestP", "o_test.go");
    let stdout = "{\"Action\":\"output\",\"Test\":\"TestO\",\"Output\":\"    x: 実際: 1\\n\"}\n{\"Action\":\"pass\",\"Test\":\"TestO\"}\n{\"Action\":\"skip\",\"Test\":\"TestP\"}\n";
    let output = p.attest_output(&[], stdout);
    (p, output)
}

/// JSON のオブジェクトのキーを、書いてある順に並べる。
fn keys(value: &JsonValue) -> Vec<&str> {
    let JsonValue::Object(items) = value else { panic!("オブジェクトではない: {value:?}") };
    let keys: Vec<&str> = items.iter().map(|(key, _)| key.as_str()).collect();
    println!("実際: キー={keys:?}");
    keys
}

/// `{"キー": "値"}` の値を、1 行の文字列にする。
fn compact(value: Option<&JsonValue>) -> String {
    let text = sdh::foundation::domain::json::compact(value.unwrap());
    println!("実際: {text}");
    text
}

#[test]
fn ac_0010_05_keys_and_values_of_the_file() {
    let (p, _) = attested();
    let text = p.receipt_text();
    let value = json_read::parse(&text).unwrap();
    let want = ["format", "commit", "dirty", "command", "exit_code", "at", "tool_version", "reader", "results", "tests", "env", "evidence"];
    assert_eq!(keys(&value), [&want[..], &["sources", "links"]].concat());
    assert!(text.starts_with("{\n  \"format\": ") && text.ends_with("\n}\n"));
    let want = r#"{"AC@0001-01-ONE":"pass","AC@0001-02":"not_run","AC@0001-03":"not_run"}"#;
    assert_eq!(compact(value.get("results")), real_ids(want));
    assert_eq!(compact(value.get("links")), real_ids(r#"{"AC@0001-01-ONE":["TestO"],"AC@0001-02":["TestP"]}"#));
    assert_eq!(compact(value.get("evidence")), r#"{"TestO":"    x: 実際: 1"}"#);
}

#[test]
fn ac_0010_06_escapes_and_reads_back() {
    let receipt = receipt_of(&["echo a > b & c"], &[("Test<A>", "pass")]);
    let text = receipt_json::write(&receipt);
    println!("実際: {text}");
    assert!(text.contains(r#""echo a \u003e b \u0026 c""#) && text.contains(r#""Test\u003cA\u003e": "pass""#));
    assert!(!text.contains(['<', '>', '&']));
    assert_eq!(receipt_json::read(&text), Ok(receipt));
}

#[test]
fn ac_0010_07_summary() {
    let (p, output) = attested();
    let want = format!(
        "受領証：.sdh/attest/{}.json（受入基準 3 件：pass 1、fail 0、not_run 2）
  合格の根拠（テストが出力した、確認した値）：受入基準 3 件のうち 1 件
  カバレッジ：記録していません（--coverage でカバレッジのファイルを渡す）
  静的解析：記録していません（--lint で静的解析の結果のファイルを渡す）
  AC@0001-02：not_run
  AC@0001-03：not_run
",
        p.head()
    );
    assert_eq!(output.stdout, real_ids(&want));
}

/// カバレッジが 5 / 10 で、2 つのツールの指摘が 1 件ずつある案件。JUnit の XML は、コマンドが書く。
fn with_quality_files() -> ReceiptProject {
    let p = ReceiptProject::without_git("", &["AC@0001-01-ONE"]).link("AC@0001-01", "TestA", "src/a/domain/o_test.go");
    p.write("cov", "mode: set\na/x.go:1.1,2.2 5 1\nb/y.go:1.1,2.2 5 0\n");
    p.write(
        "sar",
        r#"{"runs":[{"tool":{"driver":{"name":"golangci-lint"}},"results":[{"ruleId":"errcheck","level":"error","message":{"text":"m"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"a/x.go"},"region":{"startLine":7}}}]}]}]}"#,
    );
    p.write("vet", "# m/a\n{\n  \"m/a\": {\n    \"printf\": [{\"posn\": \"a/x.go:12:3\", \"message\": \"v\"}]\n  }\n}\n");
    p.write("go.txt", "{\"Action\":\"output\",\"Test\":\"TestA\",\"Output\":\"実際: 1\\n\"}\n{\"Action\":\"pass\",\"Test\":\"TestA\"}\n");
    p.workspace.init_git("dev@example.invalid");
    p.commit();
    p
}

const WRITE_JUNIT: &str = "cat go.txt; echo '<testsuite><testcase classname=\"C\" name=\"u\"/></testsuite>' > r.xml";

#[test]
fn ac_0010_41_all_keys_with_quality_results() {
    let p = with_quality_files();
    let args = ["--junit", "r.xml", "--coverage", "cov", "--lint", "sar", "--lint", "vet", "--", "sh", "-c", WRITE_JUNIT];
    p.in_child("attest", &args, &[("TZ", "Asia/Tokyo".into())]);
    let value = json_read::parse(&p.receipt_text()).unwrap();
    let want = [
        "format", "commit", "dirty", "command", "exit_code", "at", "tool_version", "reader", "results", "tests", "reports", "env", "evidence",
        "sources", "links", "coverage", "lint",
    ];
    assert_eq!(keys(&value), want);
    let text = |key: &str| value.get(key).and_then(JsonValue::as_str).unwrap();
    assert_eq!(text("format"), "sdh/attest@1");
    let shape: String = text("at").chars().map(|c| if c.is_ascii_digit() { '9' } else { c }).collect();
    println!("実際: at={} env={}", text("at"), text("env"));
    // Windows は TZ を使わず、OS の設定の時間帯で書く
    if cfg!(windows) {
        assert!(["9999-99-99T99:99:99Z", "9999-99-99T99:99:99+99:99", "9999-99-99T99:99:99-99:99"].contains(&shape.as_str()));
    } else {
        assert!(shape == "9999-99-99T99:99:99+99:99" && text("at").ends_with("+09:00"));
    }
    assert_eq!(text("env"), format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH));
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        assert_eq!(text("env"), "linux/x86_64");
    }
    assert_eq!(compact(value.get("reports")), r#"["r.xml"]"#);
    assert_eq!(compact(value.get("evidence")), r#"{"TestA":"実際: 1"}"#);
    assert_eq!(compact(value.get("sources")), r#"{"TestA":"src/a/domain/o_test.go"}"#);
    let coverage = value.get("coverage").unwrap();
    assert_eq!(keys(coverage), ["format", "unit", "files"]);
    assert_eq!(compact(coverage.get("files")), r#"{"a/x.go":[5,5],"b/y.go":[0,5]}"#);
    let lint = value.get("lint").unwrap();
    assert_eq!(keys(lint), ["tools", "findings"]);
    assert_eq!(compact(lint.get("tools")), r#"["golangci-lint","go vet"]"#);
    let findings = lint.get("findings").and_then(JsonValue::as_array).unwrap();
    assert_eq!(findings.len(), 2);
    for finding in findings {
        assert_eq!(keys(finding), ["tool", "rule", "level", "file", "line", "message"]);
    }

    let unlinked = ReceiptProject::new(&["AC@0001-01"]);
    unlinked.attest(&["--", "true"]);
    let value = json_read::parse(&unlinked.receipt_text()).unwrap();
    assert!(["evidence", "sources", "links"].iter().all(|key| !keys(&value).contains(key)));
}

#[test]
fn ac_0010_42_quality_lines_of_the_summary() {
    let p = with_quality_files();
    let output = p.attest(&["--coverage", "cov", "--lint", "sar", "--lint", "vet", "--", "sh", "-c", "cat go.txt"]);
    assert!(output.stdout.contains("\n  カバレッジ：50.0%（5 / 10 statements。go-coverprofile）\n"));
    assert!(output.stdout.contains("\n  静的解析：golangci-lint・go vet。指摘 2 件\n"));
    let empty = ReceiptProject::new(&["AC@0001-01"]);
    empty.write("cov", "mode: set\n");
    let output = empty.attest(&["--coverage", "cov", "--", "true"]);
    assert!(output.stdout.contains("\n  カバレッジ：0.0%（0 / 0 statements。go-coverprofile）\n"));
}
