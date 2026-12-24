//! 方針 RerunFilter（POL-0404-RERUN-FILTER）：受領証のコマンドを、選んだテストだけを実行するものに変える。

use std::collections::{BTreeMap, BTreeSet};

use super::outcome::TestOutcome;
use super::receipt::Receipt;
use super::test_output::{cargo_test, go_test};

/// go がテストとして実行する関数の、名前の先頭。
const GO_TEST_PREFIXES: [&str; 3] = ["Test", "Example", "Fuzz"];
/// Go の正規表現で、文字そのものを表すのに \ が要る文字。
const REGEX_SPECIALS: &str = "\\.+*?()|[]{}^$";

/// 受領証の結果と再実行の結果が違うテスト。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    pub test: String,
    pub receipt: TestOutcome,
    /// 再実行の出力に無ければ None
    pub rerun: Option<TestOutcome>,
}

/// 受領証のテストのうち、結果が pass か fail で、受領証のコマンドを再実行すれば結果が出るもの。
pub fn rerunnable_tests(receipt: &Receipt) -> Vec<String> {
    let has_result = |outcome: &TestOutcome| matches!(outcome, TestOutcome::Pass | TestOutcome::Fail);
    let tests = receipt.tests.iter().filter(|(test, outcome)| has_result(outcome) && is_rerunnable(&receipt.command, test));
    tests.map(|(test, _)| test.clone()).collect()
}

/// JUnit の XML から読んだテスト（「クラス名#テスト名」）は、再実行の標準出力に出ないので除く。
fn is_rerunnable(command: &[String], test: &str) -> bool {
    match test.rsplit_once('#') {
        None => true,
        Some((package, name)) => {
            cargo_test_position(command).is_none() && !package.contains(' ') && GO_TEST_PREFIXES.iter().any(|p| name.starts_with(p))
        }
    }
}

/// cargo test のコマンドなら、test の位置。`cargo +nightly test` も含む。
fn cargo_test_position(command: &[String]) -> Option<usize> {
    let words: Vec<&str> = command.iter().take(3).map(String::as_str).collect();
    match words[..] {
        ["cargo", "test", ..] => Some(1),
        ["cargo", toolchain, "test"] if toolchain.starts_with('+') => Some(2),
        _ => None,
    }
}

/// tests だけを実行するコマンド。go test と cargo test でなければ None。
pub fn rerun_command(command: &[String], tests: &[String]) -> Option<Vec<String>> {
    if let Some(at) = cargo_test_position(command) {
        return Some(cargo_command(&command[..=at], &command[at + 1..], tests));
    }
    match command {
        [go, test, options @ ..] if go == "go" && test == "test" => Some(go_command(options, tests)),
        _ => None,
    }
}

/// `--` の右に --exact とテストの名前を加える。元の --skip と --exact は、選んだテストが除かれないように外す。
fn cargo_command(start: &[String], options: &[String], tests: &[String]) -> Vec<String> {
    let split = options.iter().position(|arg| arg == "--").unwrap_or(options.len());
    let (cargo, libtest) = (&options[..split], options.get(split + 1..).unwrap_or(&[]));
    let mut kept = without_option(libtest, "--skip");
    kept.retain(|arg| arg != "--exact");
    [start, cargo, &["--".to_string()], &kept, &["--exact".to_string()], tests].concat()
}

/// -run にテストの名前を渡し、-json が無ければ加える。元の -run は外す。
fn go_command(options: &[String], tests: &[String]) -> Vec<String> {
    let options = without_option(options, "-run");
    // 「パッケージ#名前」は、名前だけを渡す
    let names: BTreeSet<&str> = tests.iter().map(|test| test.rsplit_once('#').map_or(test.as_str(), |(_, name)| name)).collect();
    let names: Vec<String> = names.into_iter().map(quoted_for_regex).collect();
    // 0.9.19 と同じ動き：値を別の引数に書いたオプションがあると、-run がその間に入る（spec/detail/FEAT-0024-COMPAT.md の「同じ動きにしたもの」）
    let packages = options.iter().position(|arg| !arg.starts_with('-')).unwrap_or(options.len());
    let mut command = vec!["go".to_string(), "test".to_string()];
    if !options.iter().any(|arg| arg == "-json") {
        command.push("-json".into());
    }
    command.extend_from_slice(&options[..packages]);
    command.extend(["-run".to_string(), format!("^({})$", names.join("|"))]);
    command.extend_from_slice(&options[packages..]);
    command
}

/// `名前 値` と `名前=値` の両方の書き方のオプションを除く。
fn without_option(args: &[String], name: &str) -> Vec<String> {
    let mut kept = vec![];
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == name {
            rest.next();
        } else if arg.strip_prefix(name).is_none_or(|value| !value.starts_with('=')) {
            kept.push(arg.clone());
        }
    }
    kept
}

fn quoted_for_regex(name: &str) -> String {
    name.chars().flat_map(|c| REGEX_SPECIALS.contains(c).then_some('\\').into_iter().chain([c])).collect()
}

/// 再実行の標準出力から、テストごとの結果を読む。
pub fn rerun_outcomes(command: &[String], stdout: &[u8]) -> BTreeMap<String, TestOutcome> {
    let report = if cargo_test_position(command).is_some() { cargo_test::read(stdout) } else { go_test::read(stdout) };
    report.outcomes
}

/// 再実行したテスト picked のうち、受領証と結果が違うもの。
pub fn mismatches(receipt: &Receipt, picked: &[String], rerun: &BTreeMap<String, TestOutcome>) -> Vec<Mismatch> {
    let compared = picked.iter().filter_map(|test| Some((test, receipt.tests.get(test)?, rerun.get(test))));
    let different = compared.filter(|(_, expected, actual)| *actual != Some(*expected));
    different.map(|(test, expected, actual)| Mismatch { test: test.clone(), receipt: expected.clone(), rerun: actual.cloned() }).collect()
}
