//! 前の記録を残す規則。

use super::attesting::old_junit;
use super::*;

const VERSION: &str = "version: \"2\", verify: { by: version }";
const MANUAL: &str = "verify: { by: manual, procedure: 見る }";

/// ENV-0001-A の結果が残っている案件。
fn kept(items: &[String], tests: &[&str], results: Vec<RecordedResult>) -> Workspace {
    let linked: Vec<(&str, &str)> = tests.iter().map(|name| (*name, "ENV-0001")).collect();
    let w = placed(items, &linked);
    record(&w, "linux", vec![recorded("ENV-0001-A", results)]);
    w
}

fn one() -> [String; 1] {
    [item("ENV-0001-A", TEST)]
}

fn rewrite(w: &Workspace, items: &[String]) {
    w.write(FIELD_FILE, &project(items).files().0[FIELD_FILE]);
}

#[test]
fn ac_0025_15_partial() {
    let old = || vec![result("test", "TestX", "pass", AT), result("test", "TestY", "fail", AT)];
    for (run, is_broken) in [(&[("TestX", "pass")][..], true), (&[("TestX", "pass"), ("TestY", "skip")], true), (&[("TestY", "pass")], false)] {
        let w = kept(&one(), &["TestX", "TestY"], old());
        assert_eq!(attest_results(&w, &[], run).code, i32::from(is_broken));
        assert_eq!(results(&w, "ENV-0001").contains(&format!("test TestY fail {AT}")), is_broken);
        assert_eq!(check(&w, &[]).broken().len(), usize::from(is_broken));
    }
}

/// go の結果の名前にパッケージが付くかは、同じ名前のテストが別のパッケージにもあるかで変わる。付き方が変わっても、同じテストとして扱う。
#[test]
fn go_tests_are_the_same_with_and_without_the_package() {
    for (old, id) in [("m/src/a/domain#TestX", "ENV-0001"), ("TestX", "ENV-0001")] {
        let w = kept(&one(), &["TestX"], vec![result("test", old, "fail", AT)]);
        w.write("out.log", go_json(&[("TestX", "pass")]) + "{\"Action\":\"pass\",\"Package\":\"m/other\",\"Test\":\"TestX\"}\n");
        let command = if old == "TestX" { "cat out.log" } else { "head -n 1 out.log" };
        assert_eq!(attest(&w, &["--", "sh", "-c", command]).code, 0, "{old}");
        assert_eq!(results(&w, id).len(), 1);
    }
}

#[test]
fn ac_0025_16_unlinked() {
    let w = kept(&one(), &["TestNew"], vec![result("test", "TestOld", "fail", AT)]);
    assert_eq!(attest_results(&w, &[], &[("TestNew", "skip")]).code, 1);
    assert_eq!(results(&w, "ENV-0001"), [format!("test TestOld fail {AT}")]);
    let output = attest_results(&w, &[], &[("TestNew", "pass")]);
    let left = results(&w, "ENV-0001");
    assert!(output.code == 0 && left.len() == 1 && left[0].starts_with("test TestNew pass"));
    assert!(["環境 linux", "ENV-0001-A", "TestOld", "fail"].iter().all(|part| output.stderr.contains(part)));
}

#[test]
fn ac_0025_17_rewritten() {
    let old = || vec![result("test", "TestX", "fail", AT), result("test", "TestY", "fail", AT)];
    let w = kept(&[item("ENV-0001-A", &format!("statement: 別の意味の文, {TEST}"))], &["TestX", "TestY"], old());
    attest_results(&w, &[], &[("TestX", "pass")]);
    let left = results(&w, "ENV-0001");
    assert!(left.len() == 1 && left[0].starts_with("test TestX pass"));
    assert_eq!(saved(&w, "linux").contracts[0].statement, "別の意味の文");

    let folded = "  - id: ENV-0001-A\n    statement: ENV-0001-A の前\n      提\n    used_in: [build]\n    environments: [linux]\n    breaks: b\n    verify: { by: test }\n";
    let w = kept(&[folded.to_string()], &["TestX", "TestY"], old());
    attest_results(&w, &[], &[("TestX", "pass")]);
    assert!(results(&w, "ENV-0001").contains(&format!("test TestY fail {AT}")));
}

#[test]
fn ac_0025_18_method_switch() {
    let w = kept(&[item("ENV-0001-A", VERSION)], &["TestY"], vec![result("test", "TestY", "fail", AT)]);
    assert_eq!(attest(&w, &["--version", "ENV-0001=2"]).code, 1);
    assert!(results(&w, "ENV-0001").contains(&format!("test TestY fail {AT}")));
    assert_eq!(check(&w, &[]).broken().len(), 1);
    rewrite(&w, &[item("ENV-0001-A", MANUAL)]);
    assert_eq!(attest(&w, &["--manual", "ENV-0001=pass"]).code, 0);
    assert!(results(&w, "ENV-0001").iter().all(|r| !r.starts_with("test ")));
    assert!(check(&w, &[]).broken().is_empty());
}

#[test]
fn ac_0025_19_rewrite_version() {
    for (statement, is_kept) in [("別の意味の文", false), ("ENV-0001-A の前提", true)] {
        let w = kept(&[item("ENV-0001-A", &format!("statement: {statement}, {VERSION}"))], &[], vec![result("test", "TestY", "fail", AT)]);
        assert_eq!(attest(&w, &["--version", "ENV-0001=2"]).code, i32::from(is_kept));
        let left = results(&w, "ENV-0001");
        assert_eq!(left.iter().filter(|r| r.starts_with("version ")).count(), 1);
        assert_eq!(left.iter().any(|r| r.starts_with("test TestY fail")), is_kept);
    }
}

#[test]
fn ac_0025_20_keyword() {
    let changed = |id: &str| item(id, &format!("statement: ENV-0001-A の前提, {TEST}"));
    let w = placed(&[changed("ENV-0001-B"), item("ENV-0002", TEST)], &[("TestY", "ENV-0001"), ("TestZ", "ENV-0002")]);
    record(&w, "linux", vec![recorded("ENV-0001-A", vec![result("test", "TestY", "fail", AT)])]);
    let checked = check(&w, &[]);
    assert!(checked.broken().len() == 1 && checked.broken()[0].contains("ENV-0001-B"));
    attest_results(&w, &[], &[("TestZ", "pass")]);
    assert_eq!(saved(&w, "linux").contract("ENV-0001").unwrap().id, "ENV-0001-B");
    assert_eq!(results(&w, "ENV-0001"), [format!("test TestY fail {AT}")]);
}

#[test]
fn ac_0025_63_older_result() {
    let now = now();
    for (method, name, outcome, code) in [("test", "TestX", "fail", 1), ("test", "TestX", "pass", 0), ("test", "TestOld", "fail", 1), ("manual", "", "fail", 1)] {
        let w = kept(&one(), &["TestX"], vec![result(method, name, outcome, &now)]);
        let before = w.read(LINUX);
        old_junit(&w, "m/src/a/domain", "TestX");
        let output = attest(&w, &["--junit", "report.xml"]);
        assert_eq!((output.code, w.read(LINUX)), (code, before), "{method} {name} {outcome}");
        assert!(output.stderr.lines().any(|l| l.contains("ENV-0001-A") && l.contains("TestX") && l.contains("古い")));
    }
}
