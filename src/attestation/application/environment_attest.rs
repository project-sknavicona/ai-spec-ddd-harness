//! 環境契約を確認した結果を、環境の記録に残す。

use std::collections::BTreeMap;

use crate::attestation::application::environments::environment_names;
use crate::attestation::domain::environment_record::{EnvironmentRecord, path_of};
use crate::attestation::domain::environment_update::{EnvironmentRun, JunitResult, UpdateNotice, links_from_facts, update};
use crate::attestation::domain::test_output::{cargo_test, go_test};
use crate::attestation::infrastructure::{environment_files, go_module, junit_files, test_command};
use crate::foundation::domain::text::quote;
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
/// 環境の名前が仕様に無いか、前の記録を読めないか、コマンドを実行できないか、JUnit の XML が壊れているときは、何も書かずに Err を返す。
pub fn attest_environment(
    loaded: &LoadedSpec,
    observe: &dyn Fn(&LoadedSpec) -> Vec<Fact>,
    request: &EnvironmentRequest,
    notify: &mut dyn FnMut(EnvironmentNotice),
) -> Result<EnvironmentAttested, String> {
    let root = loaded.root.as_path();
    // コマンドには時間がかかるので、結果を残せないことは、先に調べる
    known_environment(loaded, &request.environment)?;
    let load = || {
        environment_files::load(root, &request.environment).map_err(|reason| {
            format!(
                "環境の記録 {} を読めません：{reason}。前に崩れていると分かった結果を失わないよう、書き換えません。git で元に戻してください",
                path_of(&request.environment)
            )
        })
    };
    load()?;
    let mut links = links_from_facts(&observe(loaded));
    for link in links.iter_mut().filter(|link| link.file.ends_with(".go")) {
        link.package = go_module::package_of(root, &link.file);
    }
    let mut run = EnvironmentRun {
        ran_tests: !request.command.is_empty() || !request.junit.is_empty(),
        manual: request.manual.clone(),
        versions: request.versions.clone(),
        started: clock::now_rfc3339(),
        narrows_subtests: go_test::narrows_subtests(&request.command),
        ..Default::default()
    };
    let mut exit_code = 0;
    if !request.command.is_empty() {
        run.started = clock::now_rfc3339();
        let output = test_command::run(root, &request.command).map_err(|e| format!("{} を実行できません：{e}", request.command[0]))?;
        notify(EnvironmentNotice::CommandStderr(output.stderr));
        exit_code = output.exit_code;
        run.outcomes = go_test::outcomes_in_packages(&output.stdout);
        run.outcomes.extend(cargo_test::read(&output.stdout).outcomes);
    }
    run.now = clock::now_rfc3339();
    run.commit = git::head(root);
    if !request.junit.is_empty() {
        let reports = junit_files::read_all(root, &request.junit)?;
        if reports.is_empty() {
            notify(EnvironmentNotice::NoJunitFile);
        }
        for (report, written) in reports {
            let at = clock::rfc3339_of(written);
            run.junit.extend(report.outcomes.into_iter().map(|(name, outcome)| JunitResult { name, outcome, at: at.clone() }));
        }
    }
    // コマンドの実行中に、別の端末で残した結果があるかもしれないので、読み直す
    let before = load()?;
    run.read_at = clock::now_rfc3339();
    let field = loaded.spec.field.as_ref().map(|f| f.value.clone()).unwrap_or_default();
    let updated = update(before.unwrap_or_else(|| EnvironmentRecord::new(&request.environment)), &field, &links, &run);
    updated.notices.into_iter().for_each(|notice| notify(EnvironmentNotice::Update(notice)));
    let path = if updated.written.is_empty() { None } else { Some(environment_files::save(root, &updated.record)?) };
    Ok(EnvironmentAttested { record: updated.record, written: updated.written, path, exit_code })
}

/// 環境の名前が、仕様の環境契約にあるか。
fn known_environment(loaded: &LoadedSpec, environment: &str) -> Result<(), String> {
    let names = environment_names(&loaded.spec);
    if names.contains(environment) {
        return Ok(());
    }
    let known = if names.is_empty() { "ありません".to_string() } else { names.into_iter().collect::<Vec<_>>().join("・") };
    Err(format!("環境の名前 {} は、仕様の環境契約（spec/field.yaml の environments）にありません（仕様にある名前：{known}）", quote(environment)))
}
