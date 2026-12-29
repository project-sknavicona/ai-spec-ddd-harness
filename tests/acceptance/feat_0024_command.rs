//! FEAT-0024-COMPAT の受入テストのうち、コマンドを動かして確かめる部分。
//! 人の端末でしか使えない sdh examine だけは、入口の関数を、人の端末かの確認を差し替えて呼ぶ。

use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;

use super::support::confirming::{Confirming, full_project};
use super::support::spec_project::SpecProject;
use super::support::{Output, Workspace, enter};

const NO_SPEC: &str = "spec/ がありません。--root でリポジトリの根を指定してください\n";

fn sdh(w: &Workspace, args: &[&str]) -> Output {
    let output = w.sdh(args);
    println!("実際: sdh {args:?} 終了コード={}\n標準出力={}\n標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

#[test]
fn ac_0024_09_bom() {
    let w = Workspace::from_case("01-example-valid");
    let result = || {
        let json = json_read::parse(&sdh(&w, &["check", "--format", "json"]).stdout).unwrap();
        ["verdict", "findings", "unobserved"].map(|key| json.get(key).unwrap().clone())
    };
    let before = result();
    let files = w.files();
    let written = files.iter().filter(|f| f.starts_with("spec/") && f.ends_with(".yaml"));
    for file in written {
        let text = w.read(file).replace("\r\n", "\n");
        w.write(file, format!("\u{feff}{}", text.replace('\n', "\r\n")));
    }
    assert_eq!(result(), before);
}

#[test]
fn ac_0024_11_forms() {
    let w = Workspace::empty();
    for (path, content) in &SpecProject::new().files().0 {
        w.write(&format!("p/{path}"), content);
    }
    let first = sdh(&w, &["check", "--root", "p"]);
    assert!(first.stdout.starts_with("結果: ") && first.stderr.is_empty());
    for args in [&["check", "-root", "p"][..], &["check", "--root=p"], &["check", "-root=p", "--new-only=false"]] {
        assert_eq!(sdh(&w, args), first);
    }
    let story = |id: &str| format!("format: sdh/story@1\nid: {id}\nas: a\nwant: w\nso_that: s\n");
    w.write("p/spec/stories/STORY-0001.yaml", story("STORY-0001")).write("p/spec/stories/STORY-0002.yaml", story("STORY-0002"));
    let tree = sdh(&w, &["story", "tree", "STORY-0001", "--root", "p"]);
    assert!(tree.code == 0 && tree.stdout.contains("STORY-0001") && !tree.stdout.contains("STORY-0002"));
    assert_eq!(sdh(&w, &["story", "tree", "--root", "p", "STORY-0001"]), tree);
}

#[test]
fn ac_0024_12_errors() {
    let w = SpecProject::new().on_disk();
    for (args, reason, usage) in [
        (&["check", "--nope"][..], "flag provided but not defined: -nope", "Usage of check:"),
        (&["check", "--root"], "flag needs an argument: -root", "Usage of check:"),
        (&["check", "---x"], "bad flag syntax: ---x", "Usage of check:"),
        (&["check", "--new-only=maybe"], "invalid boolean value \"maybe\" for -new-only: parse error", "Usage of check:"),
        (&["story", "--depth", "x"], "invalid value \"x\" for flag -depth: parse error", "Usage of story list:"),
    ] {
        let output = sdh(&w, args);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert_eq!(output.stderr.lines().take(2).collect::<Vec<_>>(), [reason, usage]);
    }
}

#[test]
fn ac_0024_13_help() {
    let w = SpecProject::new().on_disk();
    let want = "Usage of check:
  -root string
    \tリポジトリの根 (default \".\")
  -format string
    \t出力の形（text / json / sarif）。sarif は SARIF 2.1.0（GitHub の code scanning などに載せる） (default \"text\")
  -base string
    \t比較する基点（git のコミット・枝・タグ）
  -new-only
    \t基点から新たに生じた指摘だけを出す（基点の既定は HEAD）
  -today string
    \t今日の日付（YYYY-MM-DD）。受容の見直しの期限を過ぎたかを、この日付と比較する。渡さなければ確認せず、未観測として出す
";
    for help in ["-h", "--help"] {
        let output = sdh(&w, &["check", help]);
        assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (2, "", want));
    }
}

#[test]
fn ac_0024_14_version() {
    let w = Workspace::empty();
    let want = format!("sdh {}\n", env!("CARGO_PKG_VERSION"));
    for args in [&["version"][..], &["--version"], &["version", "x"]] {
        let output = sdh(&w, args);
        assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (0, want.as_str(), ""));
    }
}

/// 使い方に出るコマンドの名前。env・complete・merge-records のほかは、0.9.19 と同じ。
const COMMANDS: &str = "init new story why contract check observe visual impact external env status explain examine approve delegate complete panel demo wording review resolve accept restart undo merge-records attest recheck ci migrate hook version";

#[test]
fn ac_0024_15_help() {
    let w = Workspace::empty();
    let help = sdh(&w, &["help"]);
    assert!(help.stdout.starts_with("使い方: sdh <コマンド> [オプション]\n"));
    let listed = help.stdout.split("コマンド:\n").nth(1).unwrap().split("\n\n").next().unwrap();
    let mut names: Vec<&str> = listed.lines().filter_map(|line| line.trim_start().split([' ', '\u{3000}']).next()).collect();
    names.dedup();
    assert_eq!(names, COMMANDS.split(' ').collect::<Vec<_>>());
    for args in [["help"], ["-h"], ["--help"]] {
        assert_eq!(sdh(&w, &args), Output { code: 0, stdout: help.stdout.clone(), stderr: String::new() });
    }
    assert_eq!(sdh(&w, &[]), Output { code: 2, stdout: String::new(), stderr: help.stdout.clone() });
    let unknown = format!("不明なコマンドです: nope\n{}", help.stdout);
    assert_eq!(sdh(&w, &["nope"]), Output { code: 2, stdout: String::new(), stderr: unknown });
}

/// 仕様の無いフォルダーを --root で指定して実行する。
fn assert_no_spec(command: &[&str]) {
    let (w, elsewhere) = (Workspace::empty(), Workspace::empty());
    let root = w.path().to_str().unwrap();
    let args = [command, &["--root", root]].concat();
    assert_eq!(sdh(&elsewhere, &args), Output { code: 2, stdout: String::new(), stderr: NO_SPEC.into() });
}

#[test]
fn ac_0024_16_no_spec() {
    for command in [&["check"][..], &["observe"], &["story"], &["external", "list"], &["new", "feature"], &["impact", "X"], &["contract", "a.rs"]] {
        assert_no_spec(command);
    }
}

#[test]
fn ac_0024_16_no_spec_for_status() {
    assert_no_spec(&["status"]);
}

/// sdh check・sdh hook stop・sdh examine が示すエラーを、「法則 位置 メッセージ」で比べる。
#[test]
fn ac_0024_36_same_result() {
    let c = Confirming::new(&full_project());
    let root = c.0.path().to_str().unwrap();
    c.replace("spec/field.yaml", "contexts: [main]", "contexts: [main, none]");

    let json = json_read::parse(&sdh(&c.0, &["check", "--format", "json"]).stdout).unwrap();
    let text = |finding: &JsonValue, key: &str| finding.get(key).unwrap().as_str().unwrap().to_string();
    let findings = json.get("findings").unwrap().as_array().unwrap();
    let errors: Vec<&JsonValue> = findings.iter().filter(|f| text(f, "severity") == "error").collect();
    assert_eq!(errors.len(), 1);
    let at = errors[0].get("trace").unwrap().as_array().unwrap()[0].as_str().unwrap();
    assert!(at.starts_with("spec/field.yaml"));
    let error = format!("{} {at} {}", text(errors[0], "law"), text(errors[0], "message"));
    println!("実際: check のエラー={error}");

    let cwd = root.replace('\\', "\\\\");
    let stopped = enter(&["hook", "stop"], &format!(r#"{{"cwd":"{cwd}","stop_hook_active":false}}"#));
    println!("実際: hook stop={stopped:?}");
    let reason = text(&json_read::parse(stopped.stdout.trim()).unwrap(), "reason");
    assert_eq!(reason, format!("この作業で新たに生じたエラーが残っています（sdh check --new-only）：{error}"));

    let examined = enter(&["examine", "field", "--root", root], "y\n");
    println!("実際: examine={examined:?}");
    assert_eq!(examined.code, 1);
    let shown: Vec<&str> = examined.stdout.lines().filter_map(|line| line.trim_start().strip_prefix("[エラー] ")).collect();
    assert_eq!(shown, [error.as_str()]);
}
