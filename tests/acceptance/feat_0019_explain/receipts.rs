//! 受領証（テストの結果の記録）の出し方。

use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::outcome::{AcceptanceResult, TestOutcome};
use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::infrastructure::receipt_files;
use sdh::foundation::infrastructure::git;

use super::pages::{Viewed, has, part_of, text};
#[cfg(unix)]
use super::running::Server;
use crate::support::confirming::{Confirming, full_project};
use crate::support::spec_project::real_ids;

const OLD_COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

/// AC-0001-01 が通過した受領証。
fn passed(commit: &str) -> Receipt {
    Receipt {
        commit: commit.to_string(),
        at: "2026-12-22T10:00:00Z".into(),
        results: [(AcceptanceId::new(&real_ids("AC@0001-01")), AcceptanceResult::from_name("pass"))].into(),
        ..Receipt::default()
    }
}

#[test]
fn ac_0019_52_verify_page_says_which_receipt() {
    let c = Confirming::new(&full_project());
    let page = || text(&Viewed::new(&c).full_text("verify"));
    assert!(has(&page(), "テストの受領証がまだありません"));

    receipt_files::save(c.0.path(), &passed(OLD_COMMIT)).unwrap();
    let old = page();
    assert!(has(&old, "今のコミットでは、まだテストの記録（受領証）を作っていません"));
    assert!(has(&old, "（コミット 0123456789ab・2026-12-22T10:00）"));

    let dirty = Receipt { dirty: true, ..passed(&git::head(c.0.path())) };
    receipt_files::save(c.0.path(), &dirty).unwrap();
    assert!(has(&page(), "この受領証は、コミットしていない変更がある状態で作られています"));
}

#[test]
fn ac_0019_53_sheet_does_not_show_old_result() {
    let c = Confirming::new(&full_project());
    receipt_files::save(c.0.path(), &passed(OLD_COMMIT)).unwrap();
    let page = Viewed::new(&c).all_decisions();
    let verify = text(part_of(&page, "verify"));
    println!("実際: 実装と検証の部分={verify}");
    assert!(has(&verify, "受領証がありません：今のコミットのテストの受領証が無い"));
    assert!(!has(&verify, "合格"));
    assert!(!has(&verify, "0123456789"));
}

#[test]
fn ac_0019_54_old_receipt_is_linked_by_code() {
    let test = "package main\n\nimport \"testing\"\n\n// AC@0001-01\nfunc TestList(t *testing.T) {}\n";
    let c = Confirming::new(&full_project().with("go.mod", "module m\n").with("src/main/list_test.go", test));
    let tests = [("TestList".to_string(), TestOutcome::Pass)].into();
    receipt_files::save(c.0.path(), &Receipt { tests, ..passed(&git::head(c.0.path())) }).unwrap();
    let page = text(&Viewed::new(&c).full_text("verify"));
    let id = real_ids("AC@0001-01");
    let rows: Vec<&str> = page.match_indices(&id).map(|(at, _)| &page[at..]).collect();
    let row = rows.iter().map(|rest| rest.chars().take(200).collect::<String>()).find(|row| row.contains("TestList"));
    println!("実際: {id} の行={row:?}");
    assert!(row.expect("根拠に TestList が無い").contains("合格"));
}

/// 本番のサーバーは、要求をまたいで結び付きの控えを使う。2 回目も、1 回目と同じ結び付きが出る。
#[cfg(unix)]
#[test]
fn ac_0019_54_old_receipt_is_linked_every_time() {
    let test = "package main\n\nimport \"testing\"\n\n// AC@0001-01\nfunc TestList(t *testing.T) {}\n";
    let c = Confirming::new(&full_project().with("go.mod", "module m\n").with("src/main/list_test.go", test));
    let tests = [("TestList".to_string(), TestOutcome::Pass)].into();
    receipt_files::save(c.0.path(), &Receipt { tests, ..passed(&git::head(c.0.path())) }).unwrap();
    let server = Server::start(&c.0);
    for time in 1..=2 {
        let page = server.page("/d/verify/*");
        let (_, rest) = page.split_once(&real_ids("<tr id=\"ac-AC@0001-01\"")).expect("受入基準の行が無い");
        let row = text(rest.split_once('>').unwrap().1.split("</tr>").next().unwrap());
        println!("実際: {time} 回目の行={row}");
        assert!(row.contains("合格") && row.contains("TestList"), "{time} 回目");
    }
}
