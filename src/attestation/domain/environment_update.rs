//! 環境の記録に、1 回の実行の結果を入れる規則：受け入れる結果（POL-0407-ENV-ACCEPT）と、残す前の結果（POL-0406-ENV-KEEP）。

use std::collections::{BTreeMap, BTreeSet};

use super::environment_record::{EnvironmentRecord, RecordedContract, RecordedResult};
use super::outcome::TestOutcome;
use super::test_link::CodeTest;
use crate::observation::domain::fact::{Fact, FactKind};
use crate::specification::domain::environment::{BY_MANUAL, BY_TEST, BY_VERSION, EnvironmentContract, method_label, same_statement};
use crate::specification::domain::identifier::number_part;

/// 環境契約を指す、コードの中のテスト。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentLink {
    /// 環境契約の ID の番号の部分
    pub number: String,
    pub test: String,
    pub file: String,
}

impl EnvironmentLink {
    fn code(&self) -> CodeTest<'_> {
        CodeTest { test: &self.test, file: &self.file }
    }

    /// 記録の結果が、このテストのものか。ファイルを移動したテストは、別のテストとして扱う。
    fn wrote(&self, result: &RecordedResult) -> bool {
        result.method == BY_TEST && result.file == self.file && self.code().is_named(&result.test)
    }
}

/// 観測事実（confirmed_by）から、環境契約とテストの結び付きを取り出す。
pub fn links_from_facts(facts: &[Fact]) -> Vec<EnvironmentLink> {
    let confirmed = facts.iter().filter(|f| f.kind() == FactKind::Trace && f.predicate() == "confirmed_by");
    confirmed.map(|f| EnvironmentLink { number: f.subject().into(), test: f.text("test").into(), file: f.text("file").into() }).collect()
}

/// 1 回の実行で分かったこと。
#[derive(Debug, Clone, Default)]
pub struct EnvironmentRun {
    /// テストの名前ごとの結果
    pub outcomes: BTreeMap<String, TestOutcome>,
    /// テストの名前ごとの、確認した時刻。無ければ [`now`](Self::now)
    pub times: BTreeMap<String, String>,
    /// テストを実行したか、JUnit の XML を渡されたか
    pub ran_tests: bool,
    /// 手作業の結果。番号の部分と、成り立つか
    pub manual: BTreeMap<String, bool>,
    /// 確認した環境のバージョン。番号の部分と値
    pub versions: BTreeMap<String, String>,
    pub now: String,
    pub commit: String,
}

/// 記録に入れなかったものと、消したもの。利用者に示す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateNotice {
    /// 仕様に合わないので、記録に入れなかった
    Rejected { id: String, reason: String },
    /// 記録より古いので、記録に入れなかった
    Older { id: String, name: String, at: String },
    /// 環境契約を指さなくなったテストの fail を削除した
    DroppedFail { id: String, test: String },
    /// 環境契約を指すテストのうち、結果が出ず、記録にも無いもの
    NoResult { id: String, tests: Vec<String> },
    /// 検証の手段がテストなのに、指すテストが無い
    NoTest { id: String },
}

/// 更新した後の記録。
#[derive(Debug, Clone, PartialEq)]
pub struct Updated {
    pub record: EnvironmentRecord,
    /// この実行の結果を入れた環境契約。1 つも無ければ、記録を書かない
    pub written: Vec<String>,
    pub notices: Vec<UpdateNotice>,
}

/// 前の記録 before に、実行の結果を入れる。contracts は仕様のすべての環境契約。
pub fn update(before: EnvironmentRecord, contracts: &[EnvironmentContract], links: &[EnvironmentLink], run: &EnvironmentRun) -> Updated {
    let mut updating = Updating { out: Updated { record: before, written: vec![], notices: vec![] }, links, run };
    updating.unknown_numbers(contracts);
    for contract in contracts {
        updating.contract(contract);
    }
    let Updating { mut out, .. } = updating;
    if !out.written.is_empty() {
        for recorded in &mut out.record.contracts {
            // 仕様で ID のキーワードを変えていれば、今の ID に直す
            if let Some(contract) = contracts.iter().find(|c| c.number() == number_part(&recorded.id)) {
                recorded.id = contract.id.clone();
            }
        }
    }
    out
}

struct Updating<'a> {
    out: Updated,
    links: &'a [EnvironmentLink],
    run: &'a EnvironmentRun,
}

impl Updating<'_> {
    fn reject(&mut self, id: &str, reason: impl Into<String>) {
        self.out.notices.push(UpdateNotice::Rejected { id: id.into(), reason: reason.into() });
    }

    /// 番号 number を指すテストの、この実行の pass と fail。
    fn test_results(&self, number: &str) -> Vec<RecordedResult> {
        let mut found: BTreeMap<(&str, &str), RecordedResult> = BTreeMap::new();
        for link in self.links.iter().filter(|link| link.number == number) {
            for name in link.code().names_in(&self.run.outcomes) {
                let outcome = &self.run.outcomes[name];
                if matches!(outcome, TestOutcome::Pass | TestOutcome::Fail) {
                    let at = self.run.times.get(name).unwrap_or(&self.run.now);
                    found.entry((&link.file, name)).or_insert_with(|| RecordedResult {
                        method: BY_TEST.into(),
                        test: name.into(),
                        file: link.file.clone(),
                        outcome: Some(outcome.clone()),
                        at: at.clone(),
                        commit: self.run.commit.clone(),
                    });
                }
            }
        }
        found.into_values().collect()
    }

    /// 結果の出たテストが指す番号のうち、仕様に無いもの。
    fn unknown_numbers(&mut self, contracts: &[EnvironmentContract]) {
        let pointed: BTreeSet<&str> = self.links.iter().map(|link| link.number.as_str()).collect();
        for number in pointed.into_iter().filter(|number| !contracts.iter().any(|c| c.number() == *number)) {
            if !self.test_results(number).is_empty() {
                self.reject(number, "テストが指していますが、仕様（spec/field.yaml の environment_contracts）にありません");
            }
        }
    }

    fn contract(&mut self, contract: &EnvironmentContract) {
        let (id, number, method) = (contract.id.as_str(), contract.number(), contract.method());
        let tested = self.test_results(number);
        let manual = self.run.manual.get(number).copied();
        let version = self.run.versions.get(number);
        let environment = self.out.record.environment.clone();
        if !contract.environments.contains(&environment) {
            if !tested.is_empty() || manual.is_some() || version.is_some() {
                self.reject(id, format!("環境 {environment} を environments に挙げていません"));
            }
            return;
        }
        let shown = method_label(method);
        if !tested.is_empty() && method != BY_TEST {
            self.reject(id, format!("検証の手段が、テストではありません（{shown}）"));
        }
        if manual.is_some() && method != BY_MANUAL {
            self.reject(id, format!("検証の手段が、手作業ではありません（{shown}）"));
        }
        match method {
            BY_TEST => {
                self.without_result(contract, &tested);
                self.results(contract, tested);
            }
            BY_MANUAL => self.results(contract, manual.map(|holds| self.manual_result(holds)).into_iter().collect()),
            BY_VERSION => {
                if let Some(version) = version {
                    self.version(contract, version);
                }
            }
            _ if version.is_some() => self.reject(id, format!("検証の手段（{shown}）では、バージョンを記録できません")),
            _ => {}
        }
    }

    fn manual_result(&self, holds: bool) -> RecordedResult {
        RecordedResult {
            method: BY_MANUAL.into(),
            outcome: Some(if holds { TestOutcome::Pass } else { TestOutcome::Fail }),
            at: self.run.now.clone(),
            commit: self.run.commit.clone(),
            ..Default::default()
        }
    }

    /// 前提の文が今と同じ、前の結果。書き直していれば、前の結果は使わないので None。
    fn before(&self, contract: &EnvironmentContract) -> Option<&RecordedContract> {
        self.out.record.contract(&contract.id).filter(|before| same_statement(&before.statement, &contract.statement))
    }

    /// テストか手作業の結果を入れる。
    fn results(&mut self, contract: &EnvironmentContract, new: Vec<RecordedResult>) {
        let id = &contract.id;
        let before = self.before(contract).cloned().unwrap_or_default();
        let (accepted, older): (Vec<_>, Vec<_>) = new.into_iter().partition(|r| !is_outdated(r, &before));
        for result in older {
            self.out.notices.push(UpdateNotice::Older { id: id.clone(), name: result.name().into(), at: result.at });
        }
        let version = self.run.versions.get(contract.number());
        if accepted.is_empty() {
            if version.is_some() {
                self.reject(id, format!("検証の手段が{}なので、バージョンは、その結果と一緒に渡してください", method_label(contract.method())));
            }
            return;
        }
        let mut results = accepted;
        for old in before.results.iter().filter(|old| old.method == contract.method()) {
            if results.iter().any(|new| new.is_same_test(old)) {
                continue;
            }
            if self.links.iter().any(|link| link.number == contract.number() && link.wrote(old)) {
                results.push(old.clone());
            } else if old.is_failed() {
                self.out.notices.push(UpdateNotice::DroppedFail { id: id.clone(), test: old.test.clone() });
            }
        }
        self.write(contract, version.cloned().unwrap_or_default(), results);
    }

    /// バージョンだけを記録する。バージョンでは挙動が分からないので、前の結果は残す。
    fn version(&mut self, contract: &EnvironmentContract, version: &str) {
        let mut results = self.before(contract).map(|before| before.results.clone()).unwrap_or_default();
        results.retain(|r| r.method != BY_VERSION);
        results.push(RecordedResult { method: BY_VERSION.into(), at: self.run.now.clone(), commit: self.run.commit.clone(), ..Default::default() });
        self.write(contract, version.into(), results);
    }

    fn write(&mut self, contract: &EnvironmentContract, version: String, results: Vec<RecordedResult>) {
        self.out.record.contracts.retain(|c| number_part(&c.id) != contract.number());
        let recorded = RecordedContract { id: contract.id.clone(), statement: contract.statement.clone(), version, results };
        self.out.record.contracts.push(recorded);
        self.out.written.push(contract.id.clone());
    }

    /// 環境契約を指すテストのうち、結果が出ず、記録にも無いもの。一部のテストの pass だけで、成り立っていると読まれないようにする。
    fn without_result(&mut self, contract: &EnvironmentContract, tested: &[RecordedResult]) {
        if !self.run.ran_tests {
            return;
        }
        let id = contract.id.clone();
        let links: Vec<&EnvironmentLink> = self.links.iter().filter(|link| link.number == contract.number()).collect();
        if links.is_empty() {
            return self.out.notices.push(UpdateNotice::NoTest { id });
        }
        let before = self.before(contract).map(|b| b.results.as_slice()).unwrap_or_default();
        let missing = links.iter().filter(|link| !tested.iter().chain(before).any(|r| link.wrote(r)));
        let tests: Vec<String> = missing.map(|link| link.test.clone()).collect();
        if !tests.is_empty() {
            self.out.notices.push(UpdateNotice::NoResult { id, tests });
        }
    }
}

/// 結果が、前の記録より古いか：同じテストの記録より古いか、残っている fail より古い pass である。
fn is_outdated(new: &RecordedResult, before: &RecordedContract) -> bool {
    before.results.iter().any(|old| {
        let hides_fail = old.is_failed() && !new.is_failed();
        (new.is_same_test(old) || hides_fail) && new.is_older_than(old)
    })
}
