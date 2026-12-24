//! 実装と検証・変更要求の要判断事項。

use sdh::attestation::domain::carry_over::FoundReceipt;
use sdh::attestation::domain::current_receipt::CurrentReceipt;
use sdh::attestation::domain::outcome::{AcceptanceResult, TestOutcome};
use sdh::attestation::domain::receipt::Receipt;
use sdh::verdict::domain::confirmed::LeftFindingAnswer;
use sdh::verdict::domain::input::JudgeInput;

use super::super::support::code_project::{code_project, go};
use super::super::support::judging::input_on_disk;
use super::example::{
    CAUSE, acceptance_id, change, change_keys, change_points, feature, first_acceptance, good_receipt, left,
    lint_with, missing_receipt, reading_a_file, requirement, verify_keys, with_out_of_field, with_receipt,
};
use super::{FEATURE, evidence, items, keys, keys_of, points_of};

#[test]
fn ac_0015_43_verify() {
    let found = points_of(&missing_receipt(), "verify");
    assert_eq!(keys(&found), ["V1:verify-receipt"]);
    assert_eq!(evidence(&found[0], "理由"), Some("今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）"));
}

#[test]
fn ac_0015_44_verify() {
    assert_eq!(verify_keys(Receipt { dirty: true, ..good_receipt() }), ["V2:verify-receipt"]);
    assert_eq!(verify_keys(good_receipt()), [""; 0]);
}

#[test]
fn ac_0015_45_verify() {
    let mut receipt = good_receipt();
    receipt.results.insert(acceptance_id(2), AcceptanceResult::Fail);
    receipt.results.insert(acceptance_id(3), AcceptanceResult::NotRun);
    let found = points_of(&with_receipt(4, receipt), "verify");
    assert_eq!(keys(&found), ["V3:verify-notpass"]);
    let listed: Vec<(&str, &str)> = found[0].items.iter().map(|item| (item.text.as_str(), item.note.as_str())).collect();
    let want = [(acceptance_id(2), "不合格"), (acceptance_id(3), "未実行"), (acceptance_id(4), "結果なし")];
    assert_eq!(listed, want.each_ref().map(|(id, result)| (id.as_str(), *result)));
    assert_eq!(verify_keys(good_receipt()), [""; 0]);
}

#[test]
fn ac_0015_46_verify() {
    for (answer, text) in [
        (LeftFindingAnswer::Declined, "意図どおりなので直さない"),
        (LeftFindingAnswer::Open, "まだ対処していない"),
        (LeftFindingAnswer::FalsePositive, "指摘の誤り"),
        (LeftFindingAnswer::Other("fixed".into()), "fixed"),
    ] {
        let found = points_of(&JudgeInput { left_findings: vec![left(answer)], ..with_receipt(1, good_receipt()) }, "verify");
        assert_eq!(keys(&found), ["V4:verify-review"]);
        assert_eq!(items(&found[0]), ["code-reviewer：src/old-api が違う"]);
        assert_eq!(found[0].items[0].note, format!("{text}（意図）\n指摘の語を含む要求：REQ-0001-01（FEAT-0001）"));
    }
    assert_eq!(verify_keys(good_receipt()), [""; 0]);
}

#[test]
fn ac_0015_47_verify() {
    let of = |files: &[&str]| {
        let found = FoundReceipt { receipt: good_receipt(), commit: "abc1234".into() };
        let files = files.iter().map(|file| file.to_string()).collect();
        points_of(&JudgeInput { receipt: Some(CurrentReceipt::new(Ok(found), files)), ..with_receipt(1, good_receipt()) }, "verify")
    };
    let found = of(&["src/a.rs", "spec/field.yaml"]);
    assert_eq!((keys(&found), items(&found[0])), (vec!["V5:verify-receipt".to_string()], vec!["src/a.rs"]));
    assert_eq!(of(&["spec/field.yaml", ".sdh/attest/x.json", "spec/approvals/model.yaml", "demo/product.yaml"]), []);
}

#[test]
fn ac_0015_48_verify() {
    let found = points_of(&with_receipt(1, Receipt { command: reading_a_file(), ..good_receipt() }), "verify");
    assert_eq!((keys(&found), items(&found[0])), (vec!["V6:verify-receipt".to_string()], vec!["result.json"]));
    assert_eq!(verify_keys(good_receipt()), [""; 0]);
}

#[test]
fn ac_0015_49_verify() {
    assert_eq!(verify_keys(Receipt { coverage: None, ..good_receipt() }), ["V7:verify-receipt"]);
    assert_eq!(verify_keys(good_receipt()), [""; 0]);
}

#[test]
fn ac_0015_50_verify() {
    assert_eq!(verify_keys(Receipt { lint: None, ..good_receipt() }), ["V8:verify-receipt"]);
}

#[test]
fn ac_0015_51_verify() {
    let of = |level, count| points_of(&with_receipt(1, Receipt { lint: Some(lint_with(level, count)), ..good_receipt() }), "verify");
    let found = of("warning", 31);
    assert_eq!((keys(&found), found[0].items.len()), (vec!["V9:verify-receipt".to_string()], 30));
    assert!(found[0].title.contains("31 件"));
    assert_eq!(items(&found[0])[0], "a.go:1　r");
    assert_eq!(keys(&of("error", 1)), ["V9:verify-receipt"]);
    assert_eq!(of("note", 1), []);
}

#[test]
fn ac_0015_52_verify() {
    let found = points_of(&with_receipt(1, Receipt { evidence: Default::default(), ..good_receipt() }), "verify");
    assert_eq!((keys(&found), items(&found[0])), (vec!["V10:verify-receipt".to_string()], vec![first_acceptance().as_str()]));
    assert_eq!(verify_keys(good_receipt()), [""; 0]);

    // 結び付きの無い受領証。テストの名前に番号が無いので、コードの観測事実が無ければ、どの受入基準のテストか分からない
    let number = first_acceptance().number().to_string();
    let test = format!("// {}-{number}\nfunc TestTotal(t *testing.T) {{}}\n", concat!("A", "C"));
    let project = code_project("[builtin/*]", &["go"], &["name: main"], &[])
        .with(FEATURE, &feature("FEAT-0001", "", &[requirement("REQ-0001-01", "e", "r")], &[(first_acceptance().as_str(), "REQ-0001-01")]))
        .with("src/main/domain/total_test.go", &go("domain", &["testing"], &test));
    let facts = input_on_disk(project.on_disk().path()).observed.facts;
    let linked: Vec<_> = facts.iter().filter(|f| f.predicate() == "tested_by").collect();
    println!("実際: テストの観測事実={linked:?}");
    let name = linked[0].text("test").to_string();
    let old = |evidence: &[(String, String)]| {
        let evidence = evidence.iter().cloned().collect();
        let receipt = Receipt { links: Default::default(), tests: [(name.clone(), TestOutcome::Pass)].into(), evidence, ..good_receipt() };
        let mut input = with_receipt(1, receipt);
        input.observed.facts = facts.clone();
        keys(&points_of(&input, "verify"))
    };
    assert_eq!(old(&[(name.clone(), "実際: 1".to_string())]), [""; 0]);
    assert_eq!(old(&[]), ["V10:verify-receipt"]);
}

#[test]
fn ac_0015_53_change() {
    for element in ["E2E-0001", "LAW-0001", "main"] {
        let found = change_points(&change("modify", &format!("[{element}]"), CAUSE));
        assert_eq!(keys_of(&found, "C1"), ["C1:chg-CHG-0001"], "{element}");
    }
    assert_eq!(change_keys("modify", "[INV-0001]", CAUSE), [""; 0]);
}

#[test]
fn ac_0015_54_change() {
    let found = change_points(&with_out_of_field(change("modify", "[INV-0001]", CAUSE)));
    assert_eq!(keys(&found), ["C2:chg-CHG-0001"]);
    assert_eq!(items(&found[0]), ["外部の決済（検査対象外）"]);
    assert_eq!(change_keys("modify", "[INV-0001]", CAUSE), [""; 0]);
}

#[test]
fn ac_0015_55_change() {
    for kind in ["shrink", "remove"] {
        assert_eq!(change_keys(kind, "[INV-0001]", CAUSE), ["C3:chg-CHG-0001"], "{kind}");
    }
    for kind in ["add", "modify"] {
        assert_eq!(change_keys(kind, "[INV-0001]", CAUSE), [""; 0], "{kind}");
    }
}

#[test]
fn ac_0015_56_change() {
    assert_eq!(change_keys("modify", "[INV-0001]", ""), ["C4:chg-CHG-0001"]);
    assert_eq!(change_keys("modify", "[INV-0001]", CAUSE), [""; 0]);
}
