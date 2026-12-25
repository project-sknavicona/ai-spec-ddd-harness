//! テストのコマンドを実行し、結果を受領証に残す。
//! 方針 DeclaredTools（POL-0403-DECLARED-TOOLS）：渡されたコマンドをそのまま実行し、sdh はコマンドを選ばない。

use std::path::Path;
use std::time::SystemTime;

use super::receipts::acceptance_ids;
use crate::attestation::domain::coverage::Coverage;
use crate::attestation::domain::lint::Lint;
use crate::attestation::domain::project_paths::ProjectPaths;
use crate::attestation::domain::receipt::{Receipt, TestRun, affects_tests};
use crate::attestation::domain::test_link::links_from_facts;
use crate::attestation::domain::test_output::{TestFormat, TestReadings};
use crate::attestation::infrastructure::{junit_files, project_location, receipt_files, test_command};
use crate::foundation::domain::date::floor_to_second;
use crate::foundation::infrastructure::{clock, git};
use crate::observation::domain::fact::Fact;
use crate::specification::application::load::LoadedSpec;

/// 実行するコマンドと、その後に読むファイル。
#[derive(Debug, Clone, Default)]
pub struct AttestRequest {
    /// テストのコマンド。空であってはならない
    pub command: Vec<String>,
    /// JUnit の XML のパターン
    pub junit: Vec<String>,
    /// カバレッジのファイル
    pub coverage: Vec<String>,
    /// 静的解析の結果のファイル
    pub lint: Vec<String>,
}

/// 受領証を作る途中で、利用者に示すこと。起きた順に渡す。
#[derive(Debug, Clone, PartialEq)]
pub enum AttestNotice {
    /// テストのコマンドの標準エラー
    CommandStderr(Vec<u8>),
    /// 実行の後に書かれた JUnit の XML が無い
    NoJunitFile,
    /// テストごとの結果を 1 つも読めない。--junit を渡されていないときだけ
    NoTestResult,
    UnreadableCoverage { file: String, reason: String },
    UnreadableLint { file: String, reason: String },
}

/// 保存した受領証。
#[derive(Debug, Clone)]
pub struct Attested {
    pub receipt: Receipt,
    /// 受領証のパス
    pub path: String,
    /// 受領証を承認と照合に使えなくした、コミットしていないファイル
    pub uncommitted: Vec<String>,
}

/// テストを実行し、受領証を保存する。facts は、コマンドを実行する前に観測した事実。
/// コマンドを実行できないか、JUnit の XML が壊れているときは、受領証を作らずに Err を返す。
pub fn attest(
    loaded: &LoadedSpec,
    facts: &[Fact],
    request: &AttestRequest,
    tool_version: &str,
    notify: &mut dyn FnMut(AttestNotice),
) -> Result<Attested, String> {
    let root = loaded.root.as_path();
    let acceptance = acceptance_ids(&loaded.spec);
    let links = links_from_facts(facts, &acceptance);
    // 更新時刻を秒までしか残さないファイルシステムでも、この実行で書かれた XML を読めるようにする
    let started = floor_to_second(SystemTime::now());
    let output = test_command::run(root, &request.command).map_err(|e| e.to_string())?;
    notify(AttestNotice::CommandStderr(output.stderr));

    let mut readings = TestReadings::from_stdout(&output.stdout);
    let mut reports = vec![];
    if request.junit.is_empty() {
        if readings.is_empty() {
            notify(AttestNotice::NoTestResult);
        }
    } else {
        let (report, read) = junit_files::read_since(root, &request.junit, started)?;
        if read.is_empty() {
            notify(AttestNotice::NoJunitFile);
        }
        readings.add(TestFormat::JunitXml, report);
        reports = read;
    }
    let paths = project_location::project_paths(root);
    let coverage = read_coverage(root, &paths, &request.coverage, notify);
    let lint = read_lint(root, &paths, &request.lint, notify);

    let run = TestRun {
        commit: git::head(root),
        uncommitted: affects_tests(git::uncommitted(root)),
        command: request.command.clone(),
        exit_code: output.exit_code,
        at: clock::now_rfc3339(),
        tool_version: tool_version.into(),
        env: format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
        readings,
        reports,
        coverage,
        lint,
    };
    let uncommitted = run.uncommitted.clone();
    let receipt = Receipt::of_run(run, &acceptance, &links);
    let path = receipt_files::save(root, &receipt)?;
    Ok(Attested { receipt, path, uncommitted })
}

/// カバレッジのファイルをすべて読んで合わせる。読めないファイルは知らせて飛ばす。1 つも読めなければ None。
fn read_coverage(root: &Path, paths: &ProjectPaths, files: &[String], notify: &mut dyn FnMut(AttestNotice)) -> Option<Coverage> {
    let mut merged: Option<Coverage> = None;
    for file in files {
        match read_text(root, file).and_then(|text| Coverage::read(paths, &text)) {
            Ok(coverage) => merged.get_or_insert_default().merge(coverage),
            Err(reason) => notify(AttestNotice::UnreadableCoverage { file: file.clone(), reason }),
        }
    }
    merged
}

/// 静的解析の結果のファイルをすべて読んで合わせる。読めないファイルは知らせて飛ばす。1 つも読めなければ None。
fn read_lint(root: &Path, paths: &ProjectPaths, files: &[String], notify: &mut dyn FnMut(AttestNotice)) -> Option<Lint> {
    let mut merged: Option<Lint> = None;
    for file in files {
        match read_text(root, file).and_then(|text| Lint::read(paths, &text)) {
            Ok(lint) => merged.get_or_insert_default().merge(lint),
            Err(reason) => notify(AttestNotice::UnreadableLint { file: file.clone(), reason }),
        }
    }
    merged
}

/// 案件のルートからの相対パスか、絶対パスのファイルを読む。
fn read_text(root: &Path, file: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(file)).map_err(|e| e.to_string())
}
