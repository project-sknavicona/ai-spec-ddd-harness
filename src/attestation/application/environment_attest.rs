//! 環境契約を確認した結果を、環境の記録に残す。

use std::collections::BTreeMap;
use std::time::SystemTime;

use crate::attestation::domain::environment_record::{EnvironmentRecord, path_of};
use crate::attestation::domain::environment_update::{EnvironmentRun, UpdateNotice, links_from_facts, update};
use crate::attestation::domain::outcome::TestOutcome;
use crate::attestation::domain::test_output::{TestReadings, TestReport};
use crate::attestation::infrastructure::{environment_files, junit_files, test_command};
use crate::foundation::infrastructure::{clock, git};
use crate::observation::domain::fact::Fact;
use crate::specification::application::load::LoadedSpec;

/// 確認する環境と、残す結果。
#[derive(Debug, Clone, Default)]
pub struct EnvironmentRequest {
    pub environment: String,
    /// テストのコマンド。渡さなければ空
    pub command: Vec<String>,
    /// JUnit の XML のパターン
    pub junit: Vec<String>,
    /// 手作業の結果。環境契約の番号の部分と、成り立つか
    pub manual: BTreeMap<String, bool>,
    /// 確認した環境のバージョン。環境契約の番号の部分と値
    pub versions: BTreeMap<String, String>,
}

/// 確認する途中で、利用者に示すこと。起きた順に渡す。
#[derive(Debug, Clone, PartialEq)]
pub enum EnvironmentNotice {
    /// テストのコマンドの標準エラー
    CommandStderr(Vec<u8>),
    /// --junit に当てはまるファイルが無い
    NoJunitFile,
    Update(UpdateNotice),
}

/// 確認した結果。
#[derive(Debug, Clone)]
pub struct EnvironmentAttested {
    /// 実行の後の記録。前の結果も含む
    pub record: EnvironmentRecord,
    /// この実行の結果を入れた環境契約
    pub written: Vec<String>,
    /// 書いた記録のパス。入れる結果が 1 つも無ければ None
    pub path: Option<String>,
    /// テストのコマンドの終了コード。渡していなければ 0
    pub exit_code: i32,
}

/// 環境契約を確認し、結果を残す。observe は、コマンドを実行する前に案件を観測する関数。
/// 前の記録を読めないか、コマンドを実行できないか、JUnit の XML が壊れているときは、何も書かずに Err を返す。
pub fn attest_environment(
    loaded: &LoadedSpec,
    observe: &dyn Fn(&LoadedSpec) -> Vec<Fact>,
    request: &EnvironmentRequest,
    notify: &mut dyn FnMut(EnvironmentNotice),
) -> Result<EnvironmentAttested, String> {
    let root = loaded.root.as_path();
    // コマンドには時間がかかるので、結果を残せないことは、先に調べる
    let before = environment_files::load(root, &request.environment).map_err(|reason| {
        format!("環境の記録 {} を読めません：{reason}。前に崩れていると分かった結果を失わないよう、書き換えません。git で元に戻してください", path_of(&request.environment))
    })?;
    let links = links_from_facts(&observe(loaded));
    let mut run = EnvironmentRun {
        ran_tests: !request.command.is_empty() || !request.junit.is_empty(),
        manual: request.manual.clone(),
        versions: request.versions.clone(),
        ..Default::default()
    };
    let mut exit_code = 0;
    if !request.command.is_empty() {
        let output = test_command::run(root, &request.command).map_err(|e| format!("{} を実行できません：{e}", request.command[0]))?;
        notify(EnvironmentNotice::CommandStderr(output.stderr));
        exit_code = output.exit_code;
        run.outcomes = TestReadings::from_stdout(&output.stdout).report().outcomes.clone();
    }
    run.now = clock::now_rfc3339();
    run.commit = git::head(root);
    if !request.junit.is_empty() {
        let reports = junit_files::read_all(root, &request.junit)?;
        if reports.is_empty() {
            notify(EnvironmentNotice::NoJunitFile);
        }
        // 同じ名前のテストがコマンドの出力にもあれば、受領証と同じく、後に読んだ JUnit の結果を使う
        for (name, (outcome, written)) in junit_results(reports) {
            run.times.insert(name.clone(), clock::rfc3339_of(written));
            run.outcomes.insert(name, outcome);
        }
    }
    let updated = update(before.unwrap_or_else(|| EnvironmentRecord::new(&request.environment)), loaded.spec.environment_contracts(), &links, &run);
    updated.notices.into_iter().for_each(|notice| notify(EnvironmentNotice::Update(notice)));
    let path = if updated.written.is_empty() { None } else { Some(environment_files::save(root, &updated.record)?) };
    Ok(EnvironmentAttested { record: updated.record, written: updated.written, path, exit_code })
}

/// JUnit の XML の、テストごとの結果と、XML が書かれた時刻。
/// 同じ名前のテストが複数のファイルにあれば、悪いほうの結果を残す。結果が同じなら、古いほうの時刻を使う。
fn junit_results(reports: Vec<(TestReport, SystemTime)>) -> BTreeMap<String, (TestOutcome, SystemTime)> {
    let mut results: BTreeMap<String, (TestOutcome, SystemTime)> = BTreeMap::new();
    for (report, written) in reports {
        for (name, outcome) in report.outcomes {
            let kept = match results.remove(&name) {
                None => (outcome, written),
                Some((before, at)) if before == outcome => (before, at.min(written)),
                Some((before, at)) => {
                    let worse = before.clone().worse(outcome);
                    let at = if worse == before { at } else { written };
                    (worse, at)
                }
            };
            results.insert(name, kept);
        }
    }
    results
}
