//! go test -json の出力。1 行に 1 つの JSON があり、ほかの行は読まない。

use std::collections::{BTreeMap, BTreeSet};

use super::TestReport;
use crate::attestation::domain::json_field::field;
use crate::attestation::domain::outcome::TestOutcome;
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::json_read;

/// 出力の行のうち、進み具合と合否を示すもの。確認した値ではないので残さない。
const PROGRESS_LINES: [&str; 5] = ["=== ", "--- ", "PASS", "FAIL", "coverage:"];

/// 出力を読む。サブテスト（`TestX/case`）は親の名前にまとめる。go は、サブテストの失敗を親の結果にも入れる。
pub fn read(stdout: &[u8]) -> TestReport {
    let events = events(stdout);
    let shared = names_in_two_packages(&events);
    let mut report = TestReport::default();
    let mut outputs: BTreeMap<String, String> = BTreeMap::new();
    for event in &events {
        if let Some((test, outcome)) = finished(event) {
            report.record(key(&shared, text(event, "Package").unwrap_or_default(), test), outcome);
        }
        if let Some((test, package, output)) = printed(event) {
            outputs.entry(key(&shared, package, test)).or_default().push_str(output);
        }
    }
    for (test, output) in outputs {
        report.keep_output(test, &output);
    }
    report
}

/// テストごとの結果。名前には、いつもパッケージを付ける（`パッケージ#名前`）。一部のパッケージだけを実行しても、どのパッケージのテストかが分かる。
pub fn outcomes_in_packages(stdout: &[u8]) -> BTreeMap<String, TestOutcome> {
    let mut report = TestReport::default();
    for event in &events(stdout) {
        if let Some((test, outcome)) = finished(event) {
            report.record(format!("{}#{test}", text(event, "Package").unwrap_or_default()), outcome);
        }
    }
    report.outcomes
}

fn events(stdout: &[u8]) -> Vec<JsonValue> {
    stdout.split(|&b| b == b'\n').filter_map(|line| json_read::parse(&String::from_utf8_lossy(line)).ok()).collect()
}

/// 終わったテストの名前と結果。サブテストは除く。
fn finished(event: &JsonValue) -> Option<(&str, TestOutcome)> {
    let (action, test) = (text(event, "Action")?, text(event, "Test")?);
    let outcome = TestOutcome::from_name(action);
    let known = !matches!(outcome, TestOutcome::Other(_));
    (known && !test.is_empty() && !test.contains('/')).then_some((test, outcome))
}

/// テストが出した出力の、親のテストの名前・パッケージ・文字。
fn printed(event: &JsonValue) -> Option<(&str, &str, &str)> {
    let get = |key| event.get(key).and_then(JsonValue::as_str);
    let (action, test, output) = (get("Action")?, get("Test")?, get("Output")?);
    if action != "output" || test.is_empty() || PROGRESS_LINES.iter().any(|p| output.trim_start().starts_with(p)) {
        return None;
    }
    Some((parent(test), get("Package").unwrap_or(""), output))
}

/// 文字列の項目。無いか null なら空、ほかの型なら None。
fn text<'a>(event: &'a JsonValue, name: &str) -> Option<&'a str> {
    match field(event, name) {
        None | Some(JsonValue::Null) => Some(""),
        Some(value) => value.as_str(),
    }
}

fn parent(test: &str) -> &str {
    test.split('/').next().unwrap_or(test)
}

/// 2 つ以上のパッケージにあるテストの名前。
fn names_in_two_packages(events: &[JsonValue]) -> BTreeSet<String> {
    let mut first: BTreeMap<&str, &str> = BTreeMap::new();
    let mut shared = BTreeSet::new();
    for event in events {
        let test = parent(text(event, "Test").unwrap_or_default());
        let package = text(event, "Package").unwrap_or_default();
        if !test.is_empty() && *first.entry(test).or_insert(package) != package {
            shared.insert(test.to_string());
        }
    }
    shared
}

/// 受領証に残す名前。2 つ以上のパッケージにあれば「パッケージ#名前」、ほかは名前だけ。
fn key(shared: &BTreeSet<String>, package: &str, test: &str) -> String {
    if shared.contains(test) { format!("{package}#{test}") } else { test.to_string() }
}
