//! コミットしていない変更と、受領証の引き継ぎ。

use sdh::attestation::domain::carry_over::NoReceipt;
use sdh::attestation::domain::current_receipt::ReceiptState;
use sdh::attestation::domain::receipt::Receipt;

use super::project::{ReceiptProject, receipt_of};

const NOT_FOUND: &str = "今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）";

/// 今のコミットに受領証がある案件と、そのコミット。
fn with_receipt(folder: &str) -> (ReceiptProject, String) {
    let p = ReceiptProject::in_folder(folder, &["AC@0001-01"]);
    let commit = p.save_receipt(receipt_of(&["true"], &[]));
    (p, commit)
}

/// 今のコミットの受領証が、commit のものとして見つかることを確かめる。
fn expect_found(p: &ReceiptProject, commit: &str) {
    assert_eq!(p.current().found().map(|found| found.commit.as_str()), Some(commit));
}

fn expect_missing(p: &ReceiptProject) {
    assert_eq!(p.current().missing().map(|reason| reason.to_string()).as_deref(), Some(NOT_FOUND));
}

#[test]
fn ac_0010_27_names_five_uncommitted_files() {
    let p = ReceiptProject::without_git("", &["AC@0001-01"]);
    p.write(".gitignore", "ign/\n");
    p.workspace.init_git("dev@example.invalid");
    p.commit();
    for n in 0..7 {
        p.write(&format!("n{n}"), "x");
    }
    p.write("ign/x", "x");
    p.write(".sdh/attest/old.json", "{}");
    let output = p.attest(&["--", "true"]);
    assert!(p.receipt().dirty);
    let want = "[注意] コミットしていない変更があるので、この受領証は承認と照合には使えません。コミットしてから、sdh attest をやり直してください：n0、n1、n2、n3、n4 ほか 2 件";
    assert_eq!(output.stdout.lines().next(), Some(want));
}

#[test]
fn ac_0010_28_records_and_demo_are_not_counted() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    for path in ["spec/approvals/verify.yaml", "demo/product.html", ".sdh/explain/readings.yaml"] {
        p.write(path, "x: 1\n");
    }
    let output = p.attest(&["--", "true"]);
    assert!(!p.receipt().dirty && !output.stdout.contains("[注意]"));

    let p = ReceiptProject::new(&["AC@0001-01"]);
    let feature = p.workspace.read("spec/features/FEAT-0001.yaml");
    p.write("spec/features/FEAT-0001.yaml", feature + "# x\n");
    p.attest(&["--", "true"]);
    assert!(p.receipt().dirty);
}

#[test]
fn ac_0010_29_changes_outside_the_project_folder() {
    let p = ReceiptProject::in_folder("app/", &["AC@0001-01"]);
    p.workspace.write("other.txt", "x");
    let output = p.attest(&["--", "true"]);
    assert!(p.receipt().dirty);
    assert!(output.stdout.lines().any(|line| line.starts_with("[注意]") && line.contains("（リポジトリの）other.txt")));
}

#[test]
fn ac_0010_30_searches_twenty_commits() {
    let (p, commit) = with_receipt("");
    let records = ["spec/approvals/verify.yaml", "demo/product.html", "spec/acceptances.yaml", ".sdh/explain/readings.yaml"];
    for n in 0..19 {
        p.write(records[n % records.len()], format!("x: {n}\n"));
        p.commit();
    }
    expect_found(&p, &commit);
    p.write(records[0], "x: 19\n");
    p.commit();
    expect_missing(&p);
}

#[test]
fn ac_0010_31_other_files_stop_the_search() {
    for case in ["code", "spec", "moved"] {
        let p = ReceiptProject::new(&["AC@0001-01"]);
        p.write("src/a.go", "package a\n");
        p.write("src/x.txt", "x\n");
        p.commit();
        p.save_receipt(receipt_of(&["true"], &[]));
        match case {
            "code" => p.write("src/a.go", "package b\n"),
            "spec" => p.write("spec/features/FEAT-0001.yaml", p.workspace.read("spec/features/FEAT-0001.yaml") + "# x\n"),
            _ => {
                p.write("spec/panels/x.txt", "x\n");
                p.workspace.remove("src/x.txt");
            }
        }
        p.commit();
        println!("実際: 場合={case}");
        expect_missing(&p);
    }
}

#[test]
fn ac_0010_32_merge_of_two_record_branches() {
    let (p, commit) = with_receipt("");
    p.workspace.git(&["checkout", "-q", "-b", "side"]);
    p.write("demo/product.html", "x");
    p.workspace.git(&["add", "demo"]);
    p.workspace.git(&["commit", "-q", "-m", "demo"]);
    p.workspace.git(&["checkout", "-q", "main"]);
    p.write("spec/approvals/verify.yaml", "x: 1\n");
    p.workspace.git(&["add", "spec"]);
    p.workspace.git(&["commit", "-q", "-m", "approval"]);
    p.workspace.git(&["merge", "-q", "--no-edit", "side"]);
    println!("実際: 親の数={}", p.workspace.git(&["rev-parse", "HEAD^@"]).lines().count());
    assert_eq!(p.workspace.git(&["rev-parse", "HEAD^@"]).lines().count(), 2);
    expect_found(&p, &commit);
}

#[test]
fn ac_0010_33_states_of_the_receipt() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.save_receipt(receipt_of(&["true"], &[]));
    assert!(matches!(p.current().state, ReceiptState::Usable(_)));
    let commit = p.save_receipt(Receipt { dirty: true, ..receipt_of(&["true"], &[]) });
    assert!(matches!(p.current().state, ReceiptState::Dirty(_)));
    let file = format!(".sdh/attest/{commit}.json");
    p.workspace.remove(&file);
    assert_eq!(p.current().state, ReceiptState::Missing(NoReceipt::NotFound));
    p.write(&file, "{ broken");
    assert_eq!(p.current().state, ReceiptState::Missing(NoReceipt::NotFound));
}

#[test]
fn ac_0010_46_merge_that_brings_untested_code() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.workspace.git(&["checkout", "-q", "-b", "old"]);
    p.write("test/a/old.go", "package a\n");
    p.commit();
    p.workspace.git(&["checkout", "-q", "main"]);
    p.write("src/a.go", "package a\n");
    p.commit();
    let commit = p.save_receipt(receipt_of(&["true"], &[]));
    p.commit();
    expect_found(&p, &commit);
    p.workspace.git(&["merge", "-q", "--no-edit", "old"]);
    expect_missing(&p);
}

#[test]
fn ac_0010_47_project_in_a_folder_of_the_repository() {
    let (p, commit) = with_receipt("app/");
    p.commit();
    expect_found(&p, &commit);

    let (p, _) = with_receipt("app/");
    p.workspace.write("other.txt", "x");
    p.workspace.git(&["add", "other.txt"]);
    p.workspace.git(&["commit", "-q", "-m", "other"]);
    expect_missing(&p);
}

#[test]
fn ac_0010_48_receipt_of_the_nearest_commit() {
    let (p, parent) = with_receipt("");
    let head = p.commit();
    p.write(&format!(".sdh/attest/{head}.json"), "{ broken");
    expect_found(&p, &parent);
    p.save_receipt(Receipt { dirty: true, ..receipt_of(&["true"], &[]) });
    expect_found(&p, &head);
    assert!(matches!(p.current().state, ReceiptState::Dirty(_)));
}
