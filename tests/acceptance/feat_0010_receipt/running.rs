//! テストのコマンドの実行と、終了コード。

use std::io::Write;
use std::process::{Command, Stdio};

use super::project::{ReceiptProject, raw_attest, results, shown};
use crate::support::Workspace;

#[test]
fn ac_0010_01_exit_code_follows_the_command_and_the_results() {
    for (outcome, command_code, want) in [("pass", 0, 0), ("pass", 3, 1), ("fail", 0, 1), ("skip", 0, 0)] {
        let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", "TestA", "a_test.go");
        let script = format!("echo '{{\"Action\":\"{outcome}\",\"Package\":\"p\",\"Test\":\"TestA\"}}'; exit {command_code}");
        let output = p.attest(&["--", "sh", "-c", &script]);
        assert_eq!(output.code, want, "{outcome} {command_code}");
        assert_eq!(p.head().len(), 40);
        assert_eq!(p.receipt().exit_code, command_code);
    }
}

#[test]
fn ac_0010_02_usage_errors_leave_no_receipt() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    let nothing = p.attest(&[]);
    let unknown = p.attest(&["--", "no-such-command-x"]);
    let empty = Workspace::empty();
    let no_spec = raw_attest(&["--root", empty.path().to_str().unwrap(), "--", "true"]);
    assert_eq!([nothing.code, unknown.code, no_spec.code], [2, 2, 2]);
    println!("実際: 受領証のフォルダー={} {}", p.exists(".sdh"), empty.join(".sdh").exists());
    assert!(!p.exists(".sdh/attest") && !empty.join(".sdh").exists());
    assert_eq!(nothing.stderr.lines().next(), Some("使い方: sdh attest [--root <パス>] [--junit <XML の場所>]... -- <テストのコマンド>"));
}

#[test]
fn ac_0010_03_runs_in_the_project_root_without_input() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    // Windows の sh の pwd は /tmp/… の形で出すので、-W で Windows のパスにする
    let pwd = if cfg!(windows) { "pwd -W >&2; cat" } else { "pwd >&2; cat" };
    let output = p.attest(&["--", "sh", "-c", pwd]);
    let root = p.root().canonicalize().unwrap();
    println!("実際: 案件のルート={}", root.display());
    assert_eq!(output.code, 0);
    let shown = output.stderr.lines().next().unwrap();
    if cfg!(windows) {
        assert_eq!(std::path::Path::new(shown).canonicalize().unwrap(), root);
    } else {
        assert_eq!(Some(shown), root.to_str());
    }

    // sdh 自身の標準入力に中身があっても、テストのコマンドには渡さない
    let mut sdh = Command::new(env!("CARGO_BIN_EXE_sdh"))
        .args(["attest", "--root", root.to_str().unwrap(), "--", "sh", "-c", "echo \"[$(cat)]\" >&2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    sdh.stdin.take().unwrap().write_all("sdh への入力\n".as_bytes()).unwrap();
    let stderr = String::from_utf8(sdh.wait_with_output().unwrap().stderr).unwrap();
    println!("実際: コマンドが読んだ標準入力={stderr:?}");
    assert_eq!(stderr.lines().next(), Some("[]"));
}

#[test]
fn ac_0010_04_without_a_commit() {
    let initialized = ReceiptProject::without_git("", &["AC@0001-01"]);
    initialized.workspace.init_git("dev@example.invalid");
    let no_repository = ReceiptProject::without_git("", &["AC@0001-01"]);
    for (p, dirty) in [(&initialized, true), (&no_repository, false)] {
        for (command, want) in [(&["true"][..], 0), (&["sh", "-c", "kill -9 $$"], 1)] {
            // Windows にはシグナルが無く、sh が kill を終了コードに置き換える
            if cfg!(windows) && want == 1 {
                continue;
            }
            let output = p.attest(&[&["--"], command].concat());
            let text = p.workspace.read(".sdh/attest/no-commit.json");
            println!("実際: 受領証={text}");
            let receipt = sdh::attestation::domain::receipt_json::read(&text).unwrap();
            assert_eq!((output.code, receipt.exit_code, receipt.dirty), (want, want, dirty));
            let first = output.stdout.lines().next().unwrap();
            assert_eq!(first.starts_with("[注意] コミットしていない変更があるので、"), dirty, "{first}");
            assert_eq!(output.stdout.contains("[注意]"), dirty);
        }
    }
}

#[test]
fn ac_0010_45_a_failure_without_a_link_does_not_fail_the_command() {
    let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", "TestA", "a_test.go");
    let output = p.attest_output(&[], "{\"Action\":\"pass\",\"Test\":\"TestA\"}\n{\"Action\":\"fail\",\"Test\":\"TestZ\"}\n");
    let receipt = p.receipt();
    assert_eq!(output.code, 0);
    assert_eq!(shown(&receipt.tests), ["TestA=pass", "TestZ=fail"]);
    assert_eq!(results(&receipt).len(), 1);
}
