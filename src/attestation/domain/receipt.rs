//! 集約 Receipt：あるコミットで実行したテストの結果の記録。

use std::collections::BTreeMap;

use super::acceptance_id::AcceptanceId;
use super::coverage::Coverage;
use super::lint::Lint;
use super::outcome::{AcceptanceResult, TestOutcome};
use super::test_link::{TestLink, acceptance_results, linked_tests, test_files};
use super::test_output::TestReadings;
use crate::specification::domain::record_place::{RECEIPTS_DIR, keeps_receipt};

/// 受領証の形式。
pub const FORMAT: &str = "sdh/attest@1";

/// 受領証。JSON にする方法は [`super::receipt_json`] にある。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Receipt {
    pub format: String,
    /// テストを実行したコミット。コミットが無ければ空
    pub commit: String,
    /// コミットしていない変更があった。承認と照合には使えない
    pub dirty: bool,
    pub command: Vec<String>,
    pub exit_code: i32,
    pub at: String,
    pub tool_version: String,
    /// 結果を読んだ形式（go-test-json・cargo-test・junit-xml を + で連結したもの。無ければ none）
    pub reader: String,
    /// 仕様のすべての受入基準の、テストの結果
    pub results: BTreeMap<AcceptanceId, AcceptanceResult>,
    /// テストの名前ごとの結果
    pub tests: BTreeMap<String, TestOutcome>,
    /// 読んだ JUnit の XML のパス
    pub reports: Vec<String>,
    /// テストを実行した環境（OS/アーキテクチャ）。古い受領証には無い
    pub env: String,
    /// テストが出力した、確認した値。受入基準に結び付いたテストのものだけを残す
    pub evidence: BTreeMap<String, String>,
    /// 受入基準に結び付いたテストの、ファイル
    pub sources: BTreeMap<String, String>,
    /// 受入基準に結び付いたテストの名前。0.9.14 までの受領証には無い
    pub links: BTreeMap<AcceptanceId, Vec<String>>,
    /// 渡されなければ None
    pub coverage: Option<Coverage>,
    /// 渡されなければ None
    pub lint: Option<Lint>,
}

/// テストのコマンドを 1 回実行して分かったこと。
#[derive(Debug, Clone, Default)]
pub struct TestRun {
    pub commit: String,
    /// コミットしていない変更のあるファイル。[`affects_tests`] で絞ったもの
    pub uncommitted: Vec<String>,
    pub command: Vec<String>,
    pub exit_code: i32,
    pub at: String,
    pub tool_version: String,
    pub env: String,
    pub readings: TestReadings,
    pub reports: Vec<String>,
    pub coverage: Option<Coverage>,
    pub lint: Option<Lint>,
}

/// コミットしていない変更のうち、テストの結果を変えるかもしれないファイル。記録とデモは数えない（INV-0401-COMMIT）。
pub fn affects_tests(uncommitted: Vec<String>) -> Vec<String> {
    uncommitted.into_iter().filter(|path| !keeps_receipt(path)).collect()
}

impl Receipt {
    /// 実行の結果から受領証を作る。acceptance は仕様のすべての受入基準、links は受入基準とコードのテストの結び付き。
    pub fn of_run(run: TestRun, acceptance: &[AcceptanceId], links: &[TestLink]) -> Receipt {
        let report = run.readings.report();
        let sources = test_files(links, &report.outcomes);
        let evidence = report.evidence.iter().filter(|(test, _)| sources.contains_key(*test));
        Receipt {
            format: FORMAT.into(),
            commit: run.commit,
            dirty: !run.uncommitted.is_empty(),
            command: run.command,
            exit_code: run.exit_code,
            at: run.at,
            tool_version: run.tool_version,
            reader: run.readings.reader(),
            results: acceptance_results(acceptance, links, &report.outcomes),
            reports: run.reports,
            env: run.env,
            evidence: evidence.map(|(test, output)| (test.clone(), output.clone())).collect(),
            links: linked_tests(acceptance, links, &report.outcomes),
            tests: report.outcomes.clone(),
            sources,
            coverage: run.coverage,
            lint: run.lint,
        }
    }

    /// 受領証を保存するパス。
    pub fn path(&self) -> String {
        path_of(if self.commit.is_empty() { "no-commit" } else { &self.commit })
    }

    /// 結果が want の受入基準の数。
    pub fn count(&self, want: &AcceptanceResult) -> usize {
        self.results.values().filter(|result| *result == want).count()
    }

    /// 受入基準に結び付いたテストの名前と結果。番号の部分が同じなら、同じ受入基準とみなす。
    /// 結び付きを残していない古い受領証では、テストの名前に書いてある ID で探す。
    pub fn tests_of(&self, id: &AcceptanceId) -> Vec<(&str, &TestOutcome)> {
        if self.links.is_empty() {
            return self.tests.iter().filter(|(test, _)| id.is_in_test_name(test)).map(|(test, o)| (test.as_str(), o)).collect();
        }
        let names = self.links.iter().filter(|(linked, _)| linked.number() == id.number()).flat_map(|(_, names)| names);
        names.filter_map(|test| Some((test.as_str(), self.tests.get(test)?))).collect()
    }

    /// 受入基準に結び付いたテストが、確認した値を出力しているか。
    pub fn has_evidence(&self, id: &AcceptanceId) -> bool {
        self.tests_of(id).iter().any(|(test, _)| self.evidence.contains_key(*test))
    }

    /// 結び付きを残していない古い受領証に、今のテストのコードとテストの名前から求めた結び付きを補う。
    /// 要判断事項と資料に使うためのもので、受領証のファイルは変えない。結び付きがあれば何もしない。
    pub fn fill_links(&mut self, acceptance: &[AcceptanceId], links: &[TestLink]) {
        if !self.links.is_empty() {
            return;
        }
        let mut filled = linked_tests(acceptance, links, &self.tests);
        for id in acceptance {
            let named: Vec<String> = self.tests_of(id).into_iter().map(|(test, _)| test.to_string()).collect();
            if !named.is_empty() {
                let names = filled.entry(id.clone()).or_default();
                names.extend(named);
                names.sort();
                names.dedup();
            }
        }
        self.links = filled;
    }
}

/// コミットの受領証のパス。
pub fn path_of(commit: &str) -> String {
    format!("{RECEIPTS_DIR}/{commit}.json")
}
