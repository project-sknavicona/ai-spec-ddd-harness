//! テストの結果の形式ごとの読み取りと、確認した値。

use std::time::{Duration, SystemTime};

use sdh::attestation::domain::outcome::AcceptanceResult;
use sdh::attestation::domain::test_link::acceptance_results;
use sdh::attestation::domain::test_output::{TestFormat, TestReadings, TestReport, junit};

use super::project::{ReceiptProject, id, link, results, shown};

fn read(stdout: &str) -> TestReadings {
    let readings = TestReadings::from_stdout(stdout.as_bytes());
    println!("実際: reader={} 出力={:?}", readings.reader(), readings.report().evidence);
    readings
}

fn event(action: &str, package: &str, test: &str) -> String {
    format!("{{\"Action\":\"{action}\",\"Package\":\"{package}\",\"Test\":\"{test}\"}}\n")
}

#[test]
fn ac_0010_08_go_results_by_function() {
    let events = [event("pass", "p", "TestA"), event("fail", "p", "TestB/sub"), event("fail", "p", "TestB"), event("skip", "p", "TestC")];
    let readings = read(&format!("go: downloading x\n{}", events.concat()));
    assert_eq!(readings.reader(), "go-test-json");
    assert_eq!(shown(&readings.report().outcomes), ["TestA=pass", "TestB=fail", "TestC=skip"]);
}

#[test]
fn ac_0010_09_same_name_in_two_go_packages() {
    let (a, b) = (event("pass", "ex.com/t/src/a", "TestX"), event("skip", "ex.com/t/src/b", "TestX"));
    let ids = [id("AC@0001-01"), id("AC@0001-02")];
    let links = [link("AC@0001-01", "TestX", "src/a/a_test.go"), link("AC@0001-02", "TestX", "src/b/b_test.go")];
    for stdout in [format!("{a}{b}"), format!("{b}{a}")] {
        let readings = read(&stdout);
        assert_eq!(shown(&readings.report().outcomes), ["ex.com/t/src/a#TestX=pass", "ex.com/t/src/b#TestX=skip"]);
        let got = acceptance_results(&ids, &links, &readings.report().outcomes);
        println!("実際: {got:?}");
        assert_eq!((&got[&ids[0]], &got[&ids[1]]), (&AcceptanceResult::Pass, &AcceptanceResult::NotRun));
    }
}

#[test]
fn ac_0010_10_cargo_results_by_path() {
    let lines = [
        "test a::ok ... ok",
        "test a::p - should panic ... ok",
        "test a::bad ... FAILED",
        "test a::ig ... ignored, slow",
        "test src/lib.rs - f (line 3) ... ok",
        "test a::b ... bench: 10 ns/iter (+/- 1)",
    ];
    let readings = read(&(lines.join("\r\n") + "\r\n"));
    assert_eq!(readings.reader(), "cargo-test");
    assert_eq!(shown(&readings.report().outcomes), ["a::bad=fail", "a::ig=skip", "a::ok=pass", "a::p=pass"]);
}

#[test]
fn ac_0010_11_same_path_in_two_cargo_binaries() {
    for lines in ["test tests::t ... ok\ntest tests::t ... FAILED\n", "test tests::t ... FAILED\ntest tests::t ... ok\n"] {
        assert_eq!(shown(&read(lines).report().outcomes), ["tests::t=fail"]);
    }
}

#[test]
fn ac_0010_12_junit_results_under_either_root() {
    let cases = r#"<testcase classname="a.B" name="ok"/><testcase classname="a.B" name="ng"><failure/></testcase><testcase classname="a.B" name="err"><error/></testcase><testcase classname="a.B" name="sk"><skipped/></testcase>"#;
    for root in ["testsuites", "testsuite"] {
        let mut report = TestReport::default();
        junit::read(format!("<{root}><testsuite><testsuite>{cases}</testsuite></testsuite></{root}>").as_bytes(), &mut report).unwrap();
        let mut readings = TestReadings::default();
        readings.add(TestFormat::JunitXml, report);
        println!("実際: reader={}", readings.reader());
        assert_eq!(readings.reader(), "junit-xml");
        assert_eq!(shown(&readings.report().outcomes), ["a.B#err=fail", "a.B#ng=fail", "a.B#ok=pass", "a.B#sk=skip"]);
    }
}

#[test]
fn ac_0010_13_old_junit_files_are_not_read() {
    let p = ReceiptProject::new(&["AC@0001-01", "AC@0001-02"]).link("AC@0001-01", "t", "a.py");
    p.write("report.xml", r#"<testsuite><testcase classname="a" name="t"/></testsuite>"#);
    let file = std::fs::File::options().write(true).open(p.root().join("report.xml")).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
    let output = p.attest(&["--junit", "report.xml", "--", "true"]);
    let want = "テストの実行の後に書かれた JUnit の XML が、report.xml にありません。";
    assert!(output.stderr.lines().any(|line| line.starts_with(want)));
    let receipt = p.receipt();
    assert_eq!(receipt.reader, "none");
    assert!(results(&receipt).iter().all(|result| result.ends_with("=not_run")));
}

#[test]
fn ac_0010_14_broken_junit_stops_the_command() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    let output = p.attest(&["--junit", "*.xml", "--", "sh", "-c", "echo '<a><b></a>' > bad.xml"]);
    assert_eq!(output.code, 2);
    assert!(output.stderr.starts_with("JUnit の XML を読めません（"));
    assert!(!p.exists(".sdh/attest"));
}

#[test]
fn ac_0010_15_go_and_junit_together() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.write("go.txt", event("pass", "p", "TestA"));
    let write = "cat go.txt; echo '<testsuite><testcase classname=\"C\" name=\"u\"/></testsuite>' > report.xml";
    p.attest(&["--junit", "report.xml", "--", "sh", "-c", write]);
    let receipt = p.receipt();
    assert_eq!(receipt.reader, "go-test-json+junit-xml");
    assert_eq!(shown(&receipt.tests), ["C#u=pass", "TestA=pass"]);
}

#[test]
fn ac_0010_16_no_readable_result() {
    let p = ReceiptProject::new(&["AC@0001-01", "AC@0001-02", "AC@0001-03"]);
    let output = p.attest(&["--", "true"]);
    assert_eq!(output.code, 0);
    assert_eq!(p.receipt().reader, "none");
    assert!(output.stdout.contains("受入基準 3 件：pass 0、fail 0、not_run 3"));
    assert!(output.stderr.starts_with("テストごとの結果を読めませんでした（go test -json・cargo test の出力ではない）。"));
}

#[test]
fn ac_0010_21_confirmed_values_of_three_formats() {
    let output = |test: &str, text: &str| format!("{{\"Action\":\"output\",\"Test\":\"{test}\",\"Output\":\"{text}\\n\"}}\n");
    let go = [
        output("TestA", "=== RUN   TestA"),
        output("TestA", "    x_test.go:12: 実際: 1"),
        output("TestA/case", "    x_test.go:20: 実際: ok"),
        output("TestA", "--- PASS: TestA (0.00s)"),
    ];
    assert_eq!(read(&go.concat()).report().evidence["TestA"], "    x_test.go:12: 実際: 1\n    x_test.go:20: 実際: ok");
    let cargo = "\nsuccesses:\n\n---- tests::a stdout ----\n実際: 3\n\n\nsuccesses:\n    tests::a\n\ntest result: ok. 1 passed\n";
    assert_eq!(read(cargo).report().evidence["tests::a"], "実際: 3");
    let mut report = TestReport::default();
    let xml = "<testsuite><testcase classname=\"a.B\" name=\"t\"><system-out><![CDATA[実際: <ok>]]></system-out></testcase></testsuite>";
    junit::read(xml.as_bytes(), &mut report).unwrap();
    println!("実際: {:?}", report.evidence);
    assert_eq!(report.evidence["a.B#t"], "実際: <ok>");
}

#[test]
fn ac_0010_22_long_output_is_cut() {
    let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", "TestA", "a_test.go").link("AC@0001-01", "TestB", "a_test.go");
    let output = |test: &str, text: &str| format!("{{\"Action\":\"output\",\"Test\":\"{test}\",\"Output\":\"{text}\"}}\n{}", event("pass", "", test));
    let (limit, over) = ("あ".repeat(3000), "あ".repeat(3001));
    p.attest_output(&[], &[output("TestA", &limit), output("TestB", &over), output("TestZ", "z")].concat());
    let evidence = p.receipt().evidence;
    println!("実際: {:?}", evidence.iter().map(|(test, text)| (test, text.chars().count())).collect::<Vec<_>>());
    assert_eq!(evidence.keys().collect::<Vec<_>>(), ["TestA", "TestB"]);
    assert_eq!(evidence["TestA"], limit);
    assert_eq!(evidence["TestB"], format!("{limit}\n…（長いので切りました）"));
}

#[test]
fn ac_0010_44_skip_comes_before_pass() {
    for stdout in ["test t ... ok\ntest t ... ignored\n", "test t ... ignored\ntest t ... ok\n"] {
        let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", "t", "tests/api.rs");
        p.attest_output(&[], stdout);
        let receipt = p.receipt();
        assert_eq!(shown(&receipt.tests), ["t=skip"]);
        assert!(results(&receipt)[0].ends_with("=not_run"));
    }
    let p = ReceiptProject::new(&["AC@0001-01"]);
    let xml = r#"<testsuite><testcase classname="a.B" name="t"/><testcase classname="a.B" name="t"><failure/></testcase></testsuite>"#;
    p.attest(&["--junit", "r.xml", "--", "sh", "-c", &format!("echo '{xml}' > r.xml")]);
    assert_eq!(shown(&p.receipt().tests), ["a.B#t=fail"]);
}

/// 同じ名前のテストの結果が 2 つの形式にあるときの、受領証のテスト・受入基準の結果・終了コード。
fn after_both(link: (&str, &str), outputs: [String; 2], junit: Option<String>) -> String {
    let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", link.0, link.1);
    p.write("out.txt", outputs.concat());
    let output = match junit {
        Some(xml) => {
            p.write("in.xml", xml);
            p.attest(&["--junit", "r.xml", "--", "sh", "-c", "cat out.txt; cat in.xml > r.xml"])
        }
        None => p.attest(&["--", "cat", "out.txt"]),
    };
    let receipt = p.receipt();
    let result = results(&receipt)[0].rsplit_once('=').unwrap().1.to_string();
    format!("{} / {result} / {}", shown(&receipt.tests).join(","), output.code)
}

/// 前に読む結果と、後から読む結果の 6 通り。
const PAIRS: [(&str, &str); 6] = [("fail", "pass"), ("pass", "fail"), ("skip", "pass"), ("pass", "skip"), ("fail", "skip"), ("skip", "fail")];

#[test]
fn ac_0010_39_last_format_wins() {
    let cargo = |outcome: &str| format!("test TestA ... {}\n", match outcome { "pass" => "ok", "fail" => "FAILED", _ => "ignored" });
    let got = PAIRS.map(|(go, rust)| after_both(("TestA", "a_test.go"), [event(go, "", "TestA"), cargo(rust)], None));
    println!("実際: {got:?}");
    assert_eq!(got, ["TestA=pass / pass / 0", "TestA=fail / fail / 1", "TestA=pass / pass / 0", "TestA=skip / not_run / 0", "TestA=skip / not_run / 0", "TestA=fail / fail / 1"]);
}

#[test]
fn ac_0010_50_last_format_wins_for_the_same_package() {
    let xml = |outcome: &str| {
        let inner = match outcome { "fail" => "<failure/>", "skip" => "<skipped/>", _ => "" };
        format!("<testsuite><testcase classname=\"ex.com/t/src/a/domain\" name=\"TestA\">{inner}</testcase></testsuite>")
    };
    let got = PAIRS.map(|(go, junit)| {
        let console = [event(go, "ex.com/t/src/a/domain", "TestA"), event("pass", "ex.com/t/src/b", "TestA")];
        after_both(("TestA", "src/a/domain/o_test.go"), console, Some(xml(junit)))
    });
    println!("実際: {got:?}");
    let want = [("pass", "pass", 0), ("fail", "fail", 1), ("pass", "pass", 0), ("skip", "not_run", 0), ("skip", "not_run", 0), ("fail", "fail", 1)];
    assert_eq!(got, want.map(|(test, result, code)| format!("ex.com/t/src/a/domain#TestA={test},ex.com/t/src/b#TestA=pass / {result} / {code}")));
}
