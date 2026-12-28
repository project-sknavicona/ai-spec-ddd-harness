//! 環境の記録：ある環境で、環境契約を確認した結果（POL-0405-ENV-RECORD）。JSON にする方法は [`super::environment_json`] にある。

use std::collections::BTreeMap;

use super::outcome::TestOutcome;
use crate::foundation::domain::date::parse_rfc3339;
use crate::specification::domain::environment::{EnvironmentContract, same_statement};
use crate::specification::domain::identifier::number_part;
use crate::specification::domain::record_place::ENVIRONMENTS_DIR;

/// 環境の記録の形式。
pub const FORMAT: &str = "sdh/environment@1";

/// 環境の名前ごとの記録。記録が無い環境は入れない。読めなければ、その理由。
pub type EnvironmentRecords = BTreeMap<String, Result<EnvironmentRecord, String>>;

/// 1 つの環境の記録。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvironmentRecord {
    /// 環境の名前
    pub environment: String,
    /// 環境契約ごとの結果。ID の順
    pub contracts: Vec<RecordedContract>,
}

/// 環境契約 1 件の、確認した結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordedContract {
    /// 仕様に書いた ID（キーワードを含む）。番号の部分で照合する
    pub id: String,
    /// 確認したときの前提の文
    pub statement: String,
    /// 確認した環境のバージョン。渡されなければ空
    pub version: String,
    pub results: Vec<RecordedResult>,
}

/// 結果 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordedResult {
    /// 検証の手段（test・manual・version）
    pub method: String,
    /// テストの名前。手段がテストでなければ空
    pub test: String,
    /// テストのファイル。手段がテストでなければ空
    pub file: String,
    /// pass か fail。手段がバージョンの比較なら None
    pub outcome: Option<TestOutcome>,
    /// 確認した時刻（RFC 3339）
    pub at: String,
    /// 確認したときのコミット。無ければ空
    pub commit: String,
}

impl EnvironmentRecord {
    pub fn new(environment: &str) -> EnvironmentRecord {
        EnvironmentRecord { environment: environment.into(), contracts: vec![] }
    }

    /// 環境契約の結果。番号の部分が同じものを返す。
    pub fn contract(&self, id: &str) -> Option<&RecordedContract> {
        self.contracts.iter().find(|c| number_part(&c.id) == number_part(id))
    }

    /// 仕様のうち、この環境で崩れている環境契約と、その fail。環境を挙げていて、前提の文が記録と同じものだけを数える。
    pub fn broken<'a>(&'a self, contracts: &'a [EnvironmentContract]) -> Vec<(&'a EnvironmentContract, Vec<&'a RecordedResult>)> {
        let listed = contracts.iter().filter(|c| c.environments.contains(&self.environment));
        let failed = |c: &'a EnvironmentContract| {
            let recorded = self.contract(&c.id).filter(|r| same_statement(&r.statement, &c.statement))?;
            let failed: Vec<_> = recorded.failed().collect();
            (!failed.is_empty()).then_some((c, failed))
        };
        listed.filter_map(failed).collect()
    }
}

impl RecordedContract {
    /// fail の結果。検証の手段は問わない。
    pub fn failed(&self) -> impl Iterator<Item = &RecordedResult> {
        self.results.iter().filter(|r| r.is_failed())
    }
}

impl RecordedResult {
    pub fn is_failed(&self) -> bool {
        self.outcome == Some(TestOutcome::Fail)
    }

    /// 人に示す名前：テストの名前。手作業なら「手作業」。
    pub fn name(&self) -> &str {
        if self.test.is_empty() { crate::specification::domain::environment::method_label(&self.method) } else { &self.test }
    }

    /// other と同じテスト（手作業とバージョンなら同じ手段）の結果か。
    pub fn is_same_test(&self, other: &RecordedResult) -> bool {
        self.method == other.method && self.file == other.file && name_in_file(&self.test, &self.file) == name_in_file(&other.test, &other.file)
    }

    /// other より前に確認した結果か。時刻は、タイムゾーンの違いを直して比較する。
    pub fn is_older_than(&self, other: &RecordedResult) -> bool {
        parse_rfc3339(&self.at) < parse_rfc3339(&other.at)
    }
}

/// 結果の名前のうち、ファイルの中でテストを見分ける部分。
/// go と Rust の結果の名前は、読んだ形式によって `#` の前（パッケージ・実行ファイル）が付いたり付かなかったりするので除く。ファイルが同じなら、除いても見分けられる。
pub fn name_in_file<'a>(name: &'a str, file: &str) -> &'a str {
    let has_optional_class = file.ends_with(".go") || file.ends_with(".rs");
    if has_optional_class { name.rsplit_once('#').map_or(name, |(_, test)| test) } else { name }
}

/// 環境の記録を保存するパス。
pub fn path_of(environment: &str) -> String {
    format!("{ENVIRONMENTS_DIR}/{environment}.json")
}
