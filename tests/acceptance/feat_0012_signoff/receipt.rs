//! 実装と検証・変更要求の確認で調べる、テストの受領証。

use sdh::confirmation::application::refusal::RefusalKind;

use super::solo::SOLO;
use crate::support::confirming::*;
use crate::support::spec_project::{SpecProject, real_ids};

const EARLIER: [&str; 4] = ["field", "strategy", "model", "feature"];
const NO_RECEIPT: &str = "今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）";
const DIRTY: &str = "受領証は、コミットしていない変更がある状態で作られています。コミットしてから sdh attest をやり直してください";
const FAILED: &str = "受領証で、通っていない受入基準があります";
const VERIFY_RECORDS: [&str; 2] = ["spec/approvals/verify.yaml", "spec/examinations/verify.yaml"];

fn has_verify_record(c: &Confirming) -> bool {
    VERIFY_RECORDS.iter().any(|path| c.exists(path))
}

#[test]
fn ac_0012_28_receipt() {
    let c = Confirming::new(&full_project());
    c.confirmed(&EARLIER);
    let output = c.run(APPROVER, &["approve", "verify"], "y\n");
    assert_eq!((output.code, output.stdout.trim_end()), (1, NO_RECEIPT));
    assert!(!has_verify_record(&c));
    // git のリポジトリの外では、確認する人のメールアドレスを端末の設定から読むので、受領証の検査だけを呼ぶ
    let c = Confirming(full_project().on_disk());
    c.confirmed(&EARLIER);
    let refused = c.with(|p| p.check_verify_receipt(&bundle("verify"))).unwrap_err();
    println!("実際: git のリポジトリでない案件={refused:?}");
    assert!(refused.kind == RefusalKind::NotReady && refused.text.contains("git のコミットが無い"));
}

#[test]
fn ac_0012_29_receipt() {
    let c = Confirming::new(&full_project());
    c.confirmed(&EARLIER).receipt(&[("0001-01", "pass")], true);
    let output = c.run(APPROVER, &["approve", "verify"], "y\n");
    assert!(output.code == 1 && output.stdout.contains(DIRTY));
}

#[test]
fn ac_0012_30_receipt() {
    let c = Confirming::new(&full_project().feature("FEAT-0002", "").feature("FEAT-0003", ""));
    c.confirmed(&EARLIER).receipt(&[("0001-01", "fail"), ("0003-01", "pass")], false);
    let output = c.run(APPROVER, &["approve", "verify"], "y\n");
    assert_eq!(output.code, 1);
    assert_eq!(output.stdout.trim_end(), real_ids(&format!("{FAILED}：AC@0001-01：fail、AC@0002-01：結果なし")));
}

#[test]
fn ac_0012_31_receipt() {
    let project = full_project().feature("FEAT-0002", "").with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", ""));
    let c = Confirming::new(&project);
    c.receipt(&[("0001-01", "fail"), ("0002-01", "fail")], false);
    let output = c.run(APPROVER, &["approve", "change:CHG-0001"], "y\n");
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("受領証で通っていないもの"));
    assert!(output.stdout.contains(&real_ids("AC@0001-01：fail")) && !output.stdout.contains(&real_ids("AC@0002-01")));
    c.receipt(&[("0001-01", "pass"), ("0002-01", "fail")], false);
    assert_eq!(c.run(APPROVER, &["approve", "change:CHG-0001", "-y"], &reasons()).code, 0);
    assert!(c.exists("spec/approvals/change-CHG-0001.yaml"));
}

/// 影響範囲をたどれないコンテキスト aside を affects に書いた変更要求。
pub fn with_untraceable_change(project: SpecProject, id: &str) -> SpecProject {
    let extra = "story: STORY-0001\n";
    let project = project.replacing("spec/strategic/context-map.yaml", "  - name: main\n", "  - name: main\n  - name: aside\n");
    project.with(&format!("spec/changes/{id}.yaml"), &change(id, "aside", extra))
}

#[test]
fn ac_0012_32_receipt() {
    // どの機能仕様も触れない Money だけを変える
    let no_acceptance = full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Money", ""));
    let untraceable = with_untraceable_change(full_project(), "CHG-0001");
    for (project, want) in [
        (no_acceptance, "影響範囲に受入基準が無いので、テストの受領証は検査していません"),
        (untraceable, "affects の要素から影響範囲をたどれないので、テストの受領証は検査していません"),
    ] {
        let output = Confirming::new(&project).run(APPROVER, &["approve", "change:CHG-0001", "-y"], &reasons());
        assert_eq!(output.code, 0);
        let (_, section) = output.stdout.split_once("■ 受領証で検査していないこと\n").expect("見出しが無い");
        assert!(section.lines().next().unwrap().contains(want));
    }
}

#[test]
fn ac_0012_65_receipt() {
    let workspace = full_project().on_disk();
    workspace.init_git(AUTHOR);
    let c = Confirming(workspace);
    c.confirmed(&EARLIER);
    let output = c.run(APPROVER, &["approve", "verify"], "y\n");
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("にコミットしていない変更があります。書いた人以外が、コミットした内容を承認します"));
    assert!(!output.stdout.contains("受領証") && !has_verify_record(&c));
}

#[test]
fn ac_0012_66_receipt() {
    for (receipt, want) in [(None, NO_RECEIPT), (Some(("pass", true)), DIRTY), (Some(("fail", false)), FAILED)] {
        let c = Confirming::new(&full_project().with("spec/harness.yaml", SOLO));
        c.confirmed(&EARLIER);
        assert_eq!(c.reviewed("verify", "").code, 0);
        if let Some((result, dirty)) = receipt {
            c.receipt(&[("0001-01", result)], dirty);
        }
        let output = c.run(AUTHOR, &["examine", "verify"], "y\n");
        assert!(output.code == 1 && output.stdout.starts_with(want));
        assert!(!has_verify_record(&c));
    }
}
