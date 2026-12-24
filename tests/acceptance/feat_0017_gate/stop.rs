//! 作業の終わりの検査。判定は、例の案件を実際に検査した結果を渡す。

use sdh::foundation::domain::json_read;

use super::project::*;
use crate::support::code_project::judged_against;
use crate::support::spec_project::{feature, real_ids};
use crate::support::{Output, Workspace};

const START: &str = "この作業で新たに生じたエラーが残っています（sdh check --new-only）：";
/// 必須の項目 carries が無い流れ。
const BROKEN_FLOW: &str = "format: sdh/flow@1\nid: FLOW-0001-A\ntitle: t\nsteps:\n  - { context: a }\n";
const FLOW_FILE: &str = "spec/flows/FLOW-0001-A.yaml";

fn stop(w: &Workspace, is_second: bool) -> Output {
    let cwd = w.path().to_str().unwrap().replace('\\', "\\\\");
    run(&["stop"], &Confirmed::default(), &format!(r#"{{"cwd":"{cwd}","stop_hook_active":{is_second}}}"#))
}

/// 指摘の無い仕様をコミットした案件。
fn committed() -> Workspace {
    let w = Workspace::empty();
    w.write("spec/harness.yaml", "format: sdh/harness@1\n");
    w.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n");
    w.write("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: a\n");
    w.init_git("h@x");
    w.commit_all("始め");
    w
}

#[test]
fn ac_0017_39_new_error() {
    let w = committed();
    assert_silent(&stop(&w, false));
    w.write(FLOW_FILE, BROKEN_FLOW);
    let reason = blocked(&stop(&w, false)).unwrap();
    let listed: Vec<&str> = reason.strip_prefix(START).unwrap().split('／').collect();
    assert!(listed.iter().any(|e| e.starts_with("SPEC-SCHEMA spec/flows/FLOW-0001-A.yaml:") && e.contains("carries")), "{listed:?}");

    // エラーが 6 件以上になる案件
    for i in 2..9 {
        w.write(&format!("spec/flows/FLOW-000{i}-A.yaml"), BROKEN_FLOW.replace("0001", &format!("000{i}")));
    }
    let reason = blocked(&stop(&w, false)).unwrap();
    let listed: Vec<&str> = reason.strip_prefix(START).unwrap().split('／').collect();
    assert_eq!(listed.len(), 6);
    let rest = listed[5].strip_prefix("ほか ").and_then(|rest| rest.strip_suffix(" 件")).unwrap();
    assert!(rest.parse::<usize>().unwrap() >= 3, "{rest}");
}

#[test]
fn ac_0017_40_second_time() {
    let w = committed();
    w.write(FLOW_FILE, BROKEN_FLOW);
    assert_silent(&stop(&w, true));
}

#[test]
fn ac_0017_41_old_or_warning() {
    let old = committed();
    old.write(FLOW_FILE, BROKEN_FLOW);
    old.commit_all("エラーを含む");
    assert_silent(&stop(&old, false));

    // 検証できない語のある要求を足すと、警告だけが増える
    let warned = committed();
    warned.write("spec/features/FEAT-0001.yaml", real_ids(&feature("FEAT-0001", "").replace("ears: e", "ears: 適切に処理する")));
    let severities = new_severities(&warned);
    println!("実際: 増えた指摘の重さ={severities:?}");
    assert!(!severities.is_empty() && severities.iter().all(|severity| severity == "warning"));
    assert_silent(&stop(&warned, false));
}

/// 最後のコミットに無い指摘の重さ。
fn new_severities(w: &Workspace) -> Vec<String> {
    let report = judged_against(w.path(), "HEAD", true);
    report.findings.iter().map(|f| f.severity.name().to_string()).collect()
}

#[test]
fn ac_0017_42_no_git() {
    let no_git = Workspace::empty();
    let no_commit = Workspace::empty();
    no_commit.init_git("h@x");
    for w in [no_git, no_commit] {
        w.write("spec/harness.yaml", "format: sdh/harness@1\n").write(FLOW_FILE, BROKEN_FLOW);
        assert_silent(&stop(&w, false));
    }
}

#[test]
fn ac_0017_49_stop_entry() {
    let w = committed();
    w.write(FLOW_FILE, BROKEN_FLOW);
    let reason = blocked(&stop(&w, false)).unwrap();
    let log = w.read(".sdh/log/hook.ndjson");
    println!("実際: hook.ndjson={log}");
    assert_eq!(log.lines().count(), 1);
    let entry = json_read::parse(log.trim()).unwrap();
    let text = |key: &str| entry.get(key).unwrap().as_str().unwrap().to_string();
    assert_eq!((text("event"), text("tool"), text("reason")), ("Stop".into(), String::new(), reason));
}
