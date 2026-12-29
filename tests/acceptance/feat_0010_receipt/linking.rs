//! 受入基準とテストの結び付きと、受入基準ごとのテストの結果。

use std::collections::BTreeMap;

use sdh::attestation::application::receipts::latest_receipt;
use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::outcome::TestOutcome;
use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::domain::test_link::{TestLink, acceptance_results};
use sdh::attestation::infrastructure::receipt_files;

use super::project::{ReceiptProject, attest_with_observation, id, link, receipt_of, results, shown};
use crate::support::Workspace;
use crate::support::judging::{checked, listed};
use crate::support::spec_project::real_ids;

/// 結び付き 1 件ずつの受入基準について、テストの結果を順に求める。
fn result_of_each(links: &[TestLink], tests: &[(&str, &str)]) -> Vec<String> {
    let outcomes: BTreeMap<String, TestOutcome> = receipt_of(&[], tests).tests;
    let ids: Vec<AcceptanceId> = links.iter().map(|link| link.acceptance.clone()).collect();
    let got: Vec<String> = acceptance_results(&ids, links, &outcomes).values().map(|result| result.name().to_string()).collect();
    println!("実際: {got:?}");
    got
}

#[test]
fn ac_0010_17_result_of_the_linked_tests() {
    let ids = ["AC@0001-01", "AC@0001-02", "AC@0001-03", "AC@0001-04", "AC@0001-05"].map(id);
    let linked = [(0, "P"), (1, "P"), (1, "F"), (2, "S"), (3, "P"), (3, "S")];
    let links: Vec<TestLink> = linked.iter().map(|(at, test)| TestLink { acceptance: ids[*at].clone(), test: test.to_string(), file: String::new() }).collect();
    let outcomes = receipt_of(&[], &[("P", "pass"), ("F", "fail"), ("S", "skip")]).tests;
    let got = acceptance_results(&ids, &links, &outcomes);
    println!("実際: {got:?}");
    assert_eq!(got.values().map(|result| result.name()).collect::<Vec<_>>(), ["pass", "fail", "not_run", "pass", "not_run"]);
}

#[test]
fn ac_0010_18_results_use_the_id_with_its_keyword() {
    let p = ReceiptProject::new(&["AC@0001-01-SOCKET"]).link("AC@0001-01", "TestA", "a_test.go");
    p.attest_output(&[], "{\"Action\":\"pass\",\"Test\":\"TestA\"}\n");
    let receipt = p.receipt();
    let whole = id("AC@0001-01-SOCKET");
    assert_eq!(results(&receipt), [format!("{whole}=pass")]);
    assert_eq!(receipt.links.keys().collect::<Vec<_>>(), [&whole]);

    // テストのコメントに書いた番号を、コード解析が読んだとき
    let p = ReceiptProject::new(&["AC@0001-01-SOCKET"]);
    p.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [main]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n");
    p.write("src/a_test.go", real_ids("package a\n\nimport \"testing\"\n\n// AC@0001-01\nfunc TestA(t *testing.T) {}\n"));
    p.write("go.txt", "{\"Action\":\"pass\",\"Test\":\"TestA\"}\n");
    p.commit();
    attest_with_observation(&p, &["--", "cat", "go.txt"]);
    let receipt = p.receipt();
    assert_eq!(results(&receipt), [format!("{whole}=pass")]);
    assert_eq!(links_of(&receipt), [format!("{whole}=TestA")]);
}

#[test]
fn ac_0010_19_junit_names() {
    let tests = [
        ("com.shop.ordering.domain.OrderTest#placesOrder", "pass"),
        ("com.shop.billing.InvoiceTest#placesOrder", "fail"),
        ("CouponTest#discount()", "pass"),
        ("test_settlement#test_floor[case1]", "pass"),
        ("Payment approves total#Payment approves total", "pass"),
    ];
    let links = [
        link("AC@0001-01", "placesOrder", "src/java/OrderTest.java"),
        link("AC@0001-02", "discount", "src/java/CouponTest.java"),
        link("AC@0001-03", "test_floor", "src/py/test_settlement.py"),
        link("AC@0001-04", "approves total", "src/ts/payment.test.ts"),
    ];
    assert_eq!(result_of_each(&links, &tests), ["pass"; 4]);
}

#[test]
fn ac_0010_20_rust_module_paths() {
    let tests = [("a::b::tests::t", "pass"), ("a::c::tests::t", "fail")];
    assert_eq!(result_of_each(&[link("AC@0001-01", "tests::t", "src/a/b.rs")], &tests), ["pass"]);
    // 絞ると 0 件になるファイルでは、絞る前の 2 件を使うので fail になる
    assert_eq!(result_of_each(&[link("AC@0001-01", "tests::t", "src/z.rs")], &tests), ["fail"]);
}

#[test]
fn ac_0010_49_junit_class_does_not_match_the_package() {
    let go = |outcome: &str| format!("{{\"Action\":\"{outcome}\",\"Package\":\"ex.com/t/src/a/domain\",\"Test\":\"TestA\"}}\n");
    let cargo = |outcome: &str| format!("test t ... {}\n", if outcome == "pass" { "ok" } else { "FAILED" });
    let languages: [(&str, &str, &dyn Fn(&str) -> String); 2] = [("TestA", "src/a/domain/o_test.go", &go), ("t", "tests/api.rs", &cargo)];
    for (test, file, stdout) in languages {
        for (console, junit) in [("pass", "fail"), ("fail", "pass")] {
            let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", test, file);
            p.write("out.txt", stdout(console));
            let failure = if junit == "fail" { "<failure/>" } else { "" };
            p.write("in.xml", format!("<testsuite><testcase classname=\"C\" name=\"{test}\">{failure}</testcase></testsuite>"));
            let output = p.attest(&["--junit", "r.xml", "--", "sh", "-c", "cat out.txt; cat in.xml > r.xml"]);
            let receipt = p.receipt();
            assert_eq!(shown(&receipt.tests), [format!("C#{test}={junit}"), format!("{test}={console}")]);
            assert!(results(&receipt)[0].ends_with("=fail"));
            assert_eq!(output.code, 1);
        }
    }
    // JUnit のクラス名が Go のパッケージなら、JUnit の 1 件に絞られ、go の fail は入らない
    let p = ReceiptProject::new(&["AC@0001-01"]).link("AC@0001-01", "TestA", "src/a/domain/o_test.go");
    p.write("out.txt", go("fail"));
    p.write("in.xml", "<testsuite><testcase classname=\"ex.com/t/src/a/domain\" name=\"TestA\"></testcase></testsuite>");
    let output = p.attest(&["--junit", "r.xml", "--", "sh", "-c", "cat out.txt; cat in.xml > r.xml"]);
    let receipt = p.receipt();
    assert_eq!(shown(&receipt.tests), ["TestA=fail", "ex.com/t/src/a/domain#TestA=pass"]);
    assert_eq!((results(&receipt), output.code), (vec![format!("{}=pass", id("AC@0001-01"))], 0));
}

/// 結び付きを「ID=テスト,テスト」の形で並べる。
fn links_of(receipt: &Receipt) -> Vec<String> {
    let shown: Vec<String> = receipt.links.iter().map(|(id, tests)| format!("{id}={}", tests.join(","))).collect();
    println!("実際: links={shown:?}");
    shown
}

#[test]
fn ac_0010_36_fills_the_links_of_an_old_receipt() {
    let (named, lower, longer) = (concat!("TestAC", "_0001_01_X"), concat!("test_ac", "000102"), concat!("TestAC", "0001010"));
    let mut receipt = receipt_of(&[], &[(named, "pass"), (lower, "pass"), (longer, "pass"), ("TestPlain", "pass")]);
    let ids = ["AC@0001-01", "AC@0001-02", "AC@0001-03"].map(id);
    receipt.fill_links(&ids, &[link("AC@0001-03", "TestPlain", "a_test.go")]);
    let want = [format!("{}={named}", ids[0]), format!("{}={lower}", ids[1]), format!("{}=TestPlain", ids[2])];
    assert_eq!(links_of(&receipt), want);
}

#[test]
fn ac_0010_37_keeps_the_links_of_the_receipt() {
    let mut receipt = receipt_of(&[], &[("TestOld", "pass"), ("TestNew", "pass")]);
    receipt.links = [(id("AC@0001-01"), vec!["TestOld".to_string()])].into();
    receipt.fill_links(&[id("AC@0001-01")], &[link("AC@0001-01", "TestNew", "a_test.go")]);
    assert_eq!(links_of(&receipt), [format!("{}=TestOld", id("AC@0001-01"))]);
}

#[test]
fn ac_0010_38_latest_receipt_by_time() {
    let w = Workspace::empty();
    for (commit, at) in [("b", "2026-01-02T00:00:00Z"), ("a", "2026-01-03T00:00:00Z")] {
        receipt_files::save(w.path(), &Receipt { commit: commit.into(), at: at.into(), ..Receipt::default() }).unwrap();
    }
    let latest = latest_receipt(w.path()).unwrap();
    println!("実際: at={}", latest.at);
    assert_eq!(latest.at, "2026-01-03T00:00:00Z");
}

#[test]
fn ac_0010_51_time_numbers() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    let feature = "format: sdh/feature@1\nid: FEAT-0X54G1A8\ntitle: t\nrequirements:\n  - { id: REQ-0X54G1A8-01, ears: e, rationale: r }\nacceptance:\n  - { id: AC@0X54G1A8-01-SHOW, requirement: REQ-0X54G1A8-01, given: g, when: w, then: t }\n  - { id: AC@0X54G1A8-02-HIDE, requirement: REQ-0X54G1A8-01, given: g, when: w, then: t }\n";
    p.write("spec/features/FEAT-0X54G1A8.yaml", real_ids(feature));
    p.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [main]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: rust, by: telescope }\n");
    p.write("src/lib.rs", "#[test]\nfn ac_0x54g1a8_01_show() {}\n\n#[test]\nfn ac_0x54g1a8_02_hide() {}\n\n#[test]\nfn ac_0001_01_old() {}\n");
    p.write("cargo.txt", "running 3 tests\ntest ac_0x54g1a8_01_show ... ok\ntest ac_0x54g1a8_02_hide ... FAILED\ntest ac_0001_01_old ... ok\n\ntest result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n");
    p.commit();
    attest_with_observation(&p, &["--", "cat", "cargo.txt"]);
    let got = results(&p.receipt());
    assert_eq!(got, ["AC@0001-01=pass", "AC@0X54G1A8-01-SHOW=pass", "AC@0X54G1A8-02-HIDE=fail"].map(real_ids));
    let (_, json) = checked(&p.root());
    let of_tests: Vec<String> = listed(&json, "findings").iter().filter(|f| f.get("law").and_then(|v| v.as_str()) == Some("AC-TEST")).map(|f| format!("{f:?}")).collect();
    println!("実際: AC-TEST={of_tests:?}");
    assert!(of_tests.is_empty());
}
