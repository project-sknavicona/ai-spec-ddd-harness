//! 作業の終わりの検査。最後のコミットとの比較も含めて確かめるため、入口から呼ぶ。

use std::path::Path;

use sdh::foundation::domain::json_read;
use sdh::verdict::domain::finding::Severity;
use sdh::verdict::domain::report::Report;

use super::project::*;
use crate::support::code_project::judged_against;
use crate::support::confirming::{AUTHOR, Confirming};
use crate::support::judging::{input_on_disk, judged};
use crate::support::planned::{confirm_to_feature, deferred, missing, ordering, report_of, with_coupon};
use crate::support::spec_project::{feature, real_ids};
use crate::support::{Output, Workspace, enter};

const START: &str = "この作業で新たに生じたエラーが残っています（sdh check --new-only）：";
/// 必須の項目 carries が無い流れ。
const BROKEN_FLOW: &str = "format: sdh/flow@1\nid: FLOW-0001-A\ntitle: t\nsteps:\n  - { context: a }\n";
const FLOW_FILE: &str = "spec/flows/FLOW-0001-A.yaml";

fn stop(w: &Workspace, is_second: bool) -> Output {
    let cwd = w.path().to_str().unwrap().replace('\\', "\\\\");
    let output = enter(&["hook", "stop"], &format!(r#"{{"cwd":"{cwd}","stop_hook_active":{is_second}}}"#));
    println!("実際: hook stop={output:?}");
    output
}

/// 差し戻しの理由に並んだもの。
fn listed(output: &Output) -> Vec<String> {
    let reason = blocked(output).unwrap();
    reason.strip_prefix(START).unwrap().split('／').map(str::to_string).collect()
}

/// 指摘のうちのエラーを「法則の ID 位置 メッセージ」にしたもの。
fn errors(report: &Report) -> Vec<String> {
    let errors = report.findings.iter().filter(|f| f.severity == Severity::Error);
    errors.map(|f| format!("{} {} {}", f.law, f.trace[0], f.message)).collect()
}

/// 基点と比べない判定。
fn judged_on_disk(root: &Path) -> Report {
    judged(&input_on_disk(root))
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
    let shown = listed(&stop(&w, false));
    assert!(shown.iter().any(|e| e.starts_with("SPEC-SCHEMA spec/flows/FLOW-0001-A.yaml:") && e.contains("carries")), "{shown:?}");

    // エラーが 6 件以上になる案件
    for i in 2..9 {
        w.write(&format!("spec/flows/FLOW-000{i}-A.yaml"), BROKEN_FLOW.replace("0001", &format!("000{i}")));
    }
    let errors = errors(&judged_against(w.path(), "HEAD", true));
    println!("実際: 新たに生じたエラー={} 件", errors.len());
    assert!(errors.len() >= 6);
    let shown = listed(&stop(&w, false));
    assert_eq!(shown.len(), 6);
    let (rest, shown) = shown.split_last().unwrap();
    assert_eq!(rest, &format!("ほか {} 件", errors.len() - 5));
    for (i, one) in shown.iter().enumerate() {
        assert!(errors.contains(one) && !shown[..i].contains(one), "{one}");
    }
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
    assert_ne!(errors(&judged_on_disk(old.path())), [""; 0]);
    assert_silent(&stop(&old, false));
    // 別のエラーを足すと、足した分だけを出す
    old.write("spec/flows/FLOW-0002-A.yaml", BROKEN_FLOW.replace("0001", "0002"));
    let shown = listed(&stop(&old, false));
    assert!(shown.iter().all(|e| e.contains("FLOW-0002") && !e.contains("FLOW-0001")), "{shown:?}");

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
        assert_ne!(errors(&judged_on_disk(w.path())), [""; 0]);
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

#[test]
fn ac_0017_53_error_that_was_deferred() {
    let c = Confirming::new(&with_coupon(ordering()));
    c.confirmed(&["field"]);
    c.commit_as(AUTHOR);
    let base = report_of(c.0.path());
    assert_eq!((missing(&base).len(), deferred(&base).len()), (0, 1));
    confirm_to_feature(&c);
    // 今はエラーになっている
    assert_eq!(missing(&report_of(c.0.path())).len(), 1);
    assert_silent(&stop(&c.0, false));
}
