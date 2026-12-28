//! sdh env attest：環境契約を本物の環境で確認し、結果を環境の記録に残す。

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP};
use crate::attestation::application::environment_attest::{EnvironmentAttested, EnvironmentNotice, EnvironmentRequest, attest_environment};
use crate::attestation::domain::environment_update::UpdateNotice;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::text::quote;
use crate::observation::application::observe::observe;
use crate::specification::application::load::load;
use crate::specification::domain::spec::Spec;

pub const USAGE: &str = "使い方: sdh env attest --environment <環境の名前> [--junit <XML の場所>]... [--manual <ENV の ID>=pass|fail]... [--version <ENV の ID>=<バージョン>]... [-- <テストのコマンド>]
  例：sdh env attest --environment linux -- go test -json ./...
  例：sdh env attest --environment windows --junit report.xml
  例：sdh env attest --environment linux --manual ENV-0003=pass（手順のとおりに確認した後で実行する）
  例：sdh env attest --environment linux --version ENV-0004=2.43.0";

/// tool_version は、実行している sdh のバージョン。
pub fn attest(args: &[String], tool_version: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    match run(args, tool_version, stdout, stderr) {
        Ok(code) => code,
        Err(reason) => {
            let _ = writeln!(stderr, "{reason}");
            EXIT_USAGE
        }
    }
}

fn run(args: &[String], tool_version: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> Result<i32, String> {
    let options = CommandOptions::new("env attest")
        .stop_at_first_positional()
        .text("root", ".", ROOT_HELP)
        .text("environment", "", "確認した環境の名前（spec/field.yaml の環境契約の environments に書いた名前）")
        .repeated("junit", "テストの JUnit の XML の場所（リポジトリの根からの相対。* を使える。何度でも書ける）。確認した時刻は、XML の更新時刻にする")
        .repeated("manual", "手作業で確認した結果（<ENV の ID>=pass か fail。何度でも書ける）")
        .repeated("version", "確認した環境のバージョン（<ENV の ID>=<バージョン>。何度でも書ける）");
    let Some(given) = options.parse(args, stderr) else { return Ok(EXIT_USAGE) };
    let (command, junit) = (given.positional().to_vec(), given.values("junit").to_vec());
    let environment = given.text("environment").to_string();
    if environment.is_empty() || (command.is_empty() && junit.is_empty() && given.values("manual").is_empty() && given.values("version").is_empty()) {
        return Err(USAGE.into());
    }
    let loaded = load(Path::new(given.text("root"))).map_err(|e| format!("{e}。--root でリポジトリの根を指定してください"))?;
    let outcome = |value: &str| match value {
        "pass" => Some(true),
        "fail" => Some(false),
        _ => None,
    };
    let version = |value: &str| (!value.trim().is_empty()).then(|| value.trim().to_string());
    let request = EnvironmentRequest {
        environment,
        command,
        junit,
        manual: by_number(&loaded.spec, "--manual", "<ENV の ID>=pass か <ENV の ID>=fail", given.values("manual"), outcome)?,
        versions: by_number(&loaded.spec, "--version", "<ENV の ID>=<バージョン>", given.values("version"), version)?,
    };
    let observe = |loaded: &_| observe(loaded, tool_version).facts;
    let attested = attest_environment(&loaded, &observe, &request, &mut |notice| {
        let _ = stderr.write_all(&notice_text(notice, &request));
    })?;
    let broken = attested.record.broken(loaded.spec.environment_contracts());
    let _ = write!(stdout, "{}", summary(&attested));
    for (contract, failed) in &broken {
        let tests: Vec<&str> = failed.iter().map(|r| r.name()).collect();
        let _ = writeln!(stdout, "  {}：崩れている（失敗：{}）", contract.id, tests.join("、"));
    }
    Ok(if attested.exit_code != 0 || !broken.is_empty() { EXIT_FAIL } else { EXIT_OK })
}

/// `<ID>=<値>` の一覧を、環境契約の番号の部分ごとの値にする。ID は、番号の部分だけでもよい。
fn by_number<T>(spec: &Spec, option: &str, form: &str, given: &[String], read: impl Fn(&str) -> Option<T>) -> Result<BTreeMap<String, T>, String> {
    let mut values = BTreeMap::new();
    for text in given {
        let wrong_form = || format!("{option} {} の形が違います（{form}）", quote(text));
        let (id, value) = text.split_once('=').ok_or_else(wrong_form)?;
        let value = read(value).ok_or_else(wrong_form)?;
        let contract = spec.environment_contracts().iter().find(|c| c.id == id || c.number() == id);
        let contract = contract.ok_or_else(|| format!("{option} の環境契約 {} は、spec/field.yaml の environment_contracts にありません", quote(id)))?;
        if values.insert(contract.number().to_string(), value).is_some() {
            return Err(format!("{option} に、環境契約 {} が 2 回あります", contract.id));
        }
    }
    Ok(values)
}

/// 標準エラーに書く内容。
fn notice_text(notice: EnvironmentNotice, request: &EnvironmentRequest) -> Vec<u8> {
    let line = match notice {
        EnvironmentNotice::CommandStderr(bytes) => return bytes,
        EnvironmentNotice::NoJunitFile => {
            format!("JUnit の XML が、{} にありません。場所が合っているかを確認してください", request.junit.join("・"))
        }
        EnvironmentNotice::Update(notice) => update_text(&notice, &request.environment),
    };
    format!("[注意] {line}\n").into_bytes()
}

fn update_text(notice: &UpdateNotice, environment: &str) -> String {
    match notice {
        UpdateNotice::Rejected { id, reason } => format!("{id} の結果を記録に入れません：{reason}"),
        UpdateNotice::Older { id, name, at } => {
            format!("{id} の {name} の結果を記録に入れません：渡した結果（{at}）が、環境の記録にある結果より古い")
        }
        UpdateNotice::BeforeCommand { id, name, at } => {
            format!("{id} の {name} の JUnit の結果を使いません：コマンドを始める前に書かれた XML（{at}）なので、コマンドの結果を使います")
        }
        UpdateNotice::Ahead { id, name, at } => {
            format!("{id} の {name} の JUnit の結果を使いません：XML の更新時刻（{at}）が今より先で、いつの結果か分かりません。時計を確認し、テストを実行し直してください")
        }
        UpdateNotice::PartOfSubtests { id, name } => format!(
            "{id} の {name} の pass を記録に入れません：-run か -skip でサブテストを絞った実行なので、ほかのサブテストを確認できていません。サブテストを絞らずに実行してください"
        ),
        UpdateNotice::Misplaced { id, name, file, outcome } => format!(
            "{id} の {name} の結果（{outcome}）を記録に入れません：テストのファイル {file} の結果と確認できません。同じ名前の別のテストか、継承したテストか、ファイルを指定した go test（パッケージで指定してください）の結果です"
        ),
        UpdateNotice::KeptOld { id, test, is_failed } => format!(
            "{id} のテスト {test} の前の{}を残しました。同じテストのほかの結果は出ましたが、この名前の結果は出ていません。このテストも実行して確認し直してください。引数や題の表示を変えたか、削除したために出ないのなら、テストの関数の名前を変えるか、前提の文を書き直すと、前の結果は使われなくなります",
            if *is_failed { " fail " } else { " pass（日数を過ぎたか、日付が先すぎる）" }
        ),
        UpdateNotice::DroppedFail { id, test } => format!(
            "環境 {environment} の記録から、{id} のテスト {test} の結果を削除しました（前の結果は fail）。今のテストは {id} を指していません。前提が成り立つかを、ほかのテストで確認できているか確認してください"
        ),
        UpdateNotice::NoResult { id, tests } => {
            format!("{id} を指すテストのうち、この実行で結果が出ず、記録にも無いものがあります：{}", tests.join("、"))
        }
        UpdateNotice::NoTest { id } => {
            format!("{id} を指すテストがありません（検証の手段はテスト）。テストの名前か直前のコメントに、環境契約の ID を書いてください")
        }
    }
}

/// 標準出力の 1 行目。
fn summary(attested: &EnvironmentAttested) -> String {
    let environment = &attested.record.environment;
    match &attested.path {
        Some(path) => format!("環境の記録：{path}（環境 {environment}。結果を残した環境契約：{}）\n", attested.written.join("・")),
        None => format!("環境 {environment} の記録に入れる結果はありませんでした\n"),
    }
}
