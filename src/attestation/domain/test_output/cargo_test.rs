//! cargo test（libtest）の出力。複数のテストの実行ファイルの出力が続いていても、まとめて読む。
//! ドキュメントのテストは、行を足すと名前が変わり、受入基準にも結び付かないので読まない。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use super::TestReport;
use crate::attestation::domain::outcome::TestOutcome;

static RESULT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^test (\S.*?)(?: - should panic(?: with .*)?)? \.\.\. (ok|FAILED|ignored(?:, .*)?)$"));
static DOC_TEST: LazyLock<Regex> = LazyLock::new(|| pattern(r" - .* \(line [0-9]+\)( - compile( fail)?)?$|\(line [0-9]+\)$"));

/// テストごとの出力の部分を終わらせる行の先頭。
const SECTION_ENDS: [&str; 4] = ["successes:", "failures:", "test result:", "running "];

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("cargo test の正規表現は正しい")
}

/// 出力を読む。名前は、クレートの中のテストのパス（`tests::rounds` の形）。
pub fn read(stdout: &[u8]) -> TestReport {
    let text = String::from_utf8_lossy(stdout);
    let mut report = TestReport::default();
    for line in text.lines() {
        if let Some((test, outcome)) = finished(line.trim_end()) {
            report.record(test, outcome);
        }
    }
    for (test, output) in outputs(&text) {
        report.keep_output(test, &output);
    }
    report
}

fn finished(line: &str) -> Option<(String, TestOutcome)> {
    let found = RESULT.captures(line)?;
    let outcome = match &found[2] {
        "ok" => TestOutcome::Pass,
        "FAILED" => TestOutcome::Fail,
        _ => TestOutcome::Skip,
    };
    (!DOC_TEST.is_match(&found[1])).then(|| (found[1].to_string(), outcome))
}

/// 「---- 名前 stdout ----」の後の行を、テストごとに集める。合格したテストの出力は、--show-output を付けたときだけ出る。
fn outputs(text: &str) -> BTreeMap<String, String> {
    let mut outputs: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<&str> = None;
    for line in text.lines() {
        if let Some(test) = line.strip_prefix("---- ").and_then(|rest| rest.strip_suffix(" stdout ----")) {
            current = Some(test);
        } else if SECTION_ENDS.iter().any(|end| line.starts_with(end)) {
            current = None;
        } else if let Some(test) = current {
            let output = outputs.entry(test.to_string()).or_default();
            output.push_str(line);
            output.push('\n');
        }
    }
    outputs
}
