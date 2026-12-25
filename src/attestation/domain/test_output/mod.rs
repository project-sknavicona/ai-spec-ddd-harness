//! テストの結果の形式と、読んだ結果。形式ごとの読み方は、下のモジュールにある。

pub mod cargo_test;
pub mod go_test;
pub mod junit;

use std::collections::BTreeMap;

use super::outcome::TestOutcome;

/// 残す出力の長さの上限（字）。
const OUTPUT_LIMIT: usize = 3000;

/// テストの結果の形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestFormat {
    GoTestJson,
    CargoTest,
    JunitXml,
}

impl TestFormat {
    /// 受領証の reader に書く名前。
    pub fn name(self) -> &'static str {
        match self {
            TestFormat::GoTestJson => "go-test-json",
            TestFormat::CargoTest => "cargo-test",
            TestFormat::JunitXml => "junit-xml",
        }
    }
}

/// 1 つの形式から読んだ、テストごとの結果と、テストが出した出力。キーはテストの名前。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TestReport {
    pub outcomes: BTreeMap<String, TestOutcome>,
    pub evidence: BTreeMap<String, String>,
}

impl TestReport {
    /// 結果を 1 件加える。同じ名前の結果がもうあれば、優先するほうを残す。
    pub fn record(&mut self, test: String, outcome: TestOutcome) {
        let kept = match self.outcomes.remove(&test) {
            Some(before) => before.worse(outcome),
            None => outcome,
        };
        self.outcomes.insert(test, kept);
    }

    /// 出力を、上限の長さにして残す。空なら残さない。
    fn keep_output(&mut self, test: String, output: &str) {
        let output = limited(output);
        if !output.is_empty() {
            self.evidence.insert(test, output);
        }
    }
}

/// 後ろの空白を除き、上限を超えた分を切る。
fn limited(output: &str) -> String {
    let output = output.trim_end();
    match output.char_indices().nth(OUTPUT_LIMIT) {
        Some((end, _)) => format!("{}\n…（長いので切りました）", &output[..end]),
        None => output.to_string(),
    }
}

/// 1 回の実行で読めた、すべての形式の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TestReadings {
    formats: Vec<TestFormat>,
    report: TestReport,
}

impl TestReadings {
    /// テストのコマンドの標準出力を、go test -json と cargo test の両方の形式として読む。
    pub fn from_stdout(stdout: &[u8]) -> TestReadings {
        let mut readings = TestReadings::default();
        readings.add(TestFormat::GoTestJson, go_test::read(stdout));
        readings.add(TestFormat::CargoTest, cargo_test::read(stdout));
        readings
    }

    /// 形式を 1 つ加える。結果が 1 件も無ければ、形式の名前は残さない。
    pub fn add(&mut self, format: TestFormat, report: TestReport) {
        if !report.outcomes.is_empty() {
            self.formats.push(format);
        }
        // 0.9.19 と同じ動き：同じ名前のテストが 2 つの形式にあると、後から読んだ結果だけが残る（spec/detail/FEAT-0024-COMPAT.md の「同じ動きにしたもの」）
        self.report.outcomes.extend(report.outcomes);
        self.report.evidence.extend(report.evidence);
    }

    /// 読めた形式の名前を + で連結したもの。1 つも読めなければ none。
    pub fn reader(&self) -> String {
        if self.formats.is_empty() {
            return "none".into();
        }
        self.formats.iter().map(|f| f.name()).collect::<Vec<_>>().join("+")
    }

    pub fn is_empty(&self) -> bool {
        self.formats.is_empty()
    }

    pub fn report(&self) -> &TestReport {
        &self.report
    }
}
