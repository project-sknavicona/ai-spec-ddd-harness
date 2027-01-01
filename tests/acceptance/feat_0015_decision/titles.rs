//! `sdh resolve` の一覧に出る題名と、対処の記録に残る題名。すべての規則に当たる案件を、フォルダーに置いて調べる。

use sdh::attestation::infrastructure::receipt_files;
use sdh::confirmation::infrastructure::record_files::RecordFiles;
use sdh::foundation::infrastructure::git;

use super::super::support::confirming::{APPROVER, AUTHOR, Confirming, bundle};
use super::*;
use example::{POLESTARS, good_receipt, reading_a_file, requirement, with_polestars};
use sdh::attestation::domain::receipt::Receipt;
use sdh::verdict::domain::confirmed::SignoffKind;

/// 一覧の番号をすべて指定して対処を記録し、題名が一覧と同じことを確かめる。当たった規則を返す。
fn resolve_all(c: &Confirming, name: &str) -> String {
    let listed = c.run(AUTHOR, &["resolve", name], "").stdout;
    let lines: Vec<&str> = listed.lines().collect();
    let keys: Vec<&str> = lines.iter().step_by(2).map(|line| line.split_once('　').unwrap().1).collect();
    let titles: Vec<&str> = lines.iter().skip(1).step_by(2).map(|line| line.strip_prefix("  ").unwrap()).collect();
    for number in 1..=titles.len() {
        assert_eq!(c.run(AUTHOR, &["resolve", "--note", "直した", name, &number.to_string()], "").code, 0);
    }
    let entries = RecordFiles::new(c.0.path()).resolutions(&bundle(name)).unwrap().entries;
    assert!(!titles.is_empty());
    assert_eq!(entries.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), titles);
    let mut rules: Vec<&str> = keys.iter().map(|key| key.split(':').next().unwrap()).collect();
    rules.dedup();
    println!("実際: {name} の規則={rules:?}");
    rules.join("・")
}

#[test]
fn ac_0015_80_titles_of_field_strategy_and_feature() {
    let rules = |project: SpecProject, name: &str| resolve_all(&Confirming::new(&project), name);
    assert_eq!(rules(every_field_rule(), "field"), "F1・F2・F3・F4・F5・F6・F7・F8・F10");
    let external = "external_contracts: [{ name: x, kind: api, provider: p }]";
    assert_eq!(rules(clean_field().replacing(FIELD_FILE, "external_contracts: []", external), "field"), "F9");
    assert_eq!(rules(every_strategy_rule(), "strategy"), "S2・S3・S4・S5・S6・S8・S9・S7");
    assert_eq!(rules(unrelated(), "strategy"), "S1・S7");
    assert_eq!(rules(every_feature_rule(), "feature"), "R1・R2・R3・R10・R5・R7・R6・R8・R4・R9");
}

#[test]
fn ac_0015_80_titles_of_model_and_change() {
    // 承認した後に、手本コードの一覧を変える
    let project = with_polestars(reasons(&["", "旧版と同じ", "旧版と同じ。上限は 5 件に決めた", "旧版と同じ", "監査の求め"]));
    let c = Confirming::new(&project);
    c.signed(SignoffKind::Approval, "model", APPROVER, "2026-01-01T01:00:00Z");
    c.commit(POLESTARS, &(c.0.read(POLESTARS) + "# 注釈\n"));
    assert_eq!(resolve_all(&c, "model"), "M1・M3・M4・M5・M2");
    assert_eq!(resolve_all(&Confirming::new(&every_change_rule()), "change:CHG-0001"), "C1・C2・C3・C4");
}

#[test]
fn ac_0015_80_titles_of_verify() {
    let acceptance = [("AC@0001-01", "REQ-0001-01"), ("AC@0001-02", "REQ-0001-01")];
    let list = [requirement("REQ-0001-01", "src/old-api を読む", "r")];
    let project = SpecProject::new().with(FEATURE, &feature("FEAT-0001", "", &list, &acceptance));
    assert_eq!(resolve_all(&Confirming::new(&project), "verify"), "V1");
    for (lint, eighth) in [(None, "V8"), (Some(lint_with("error", 2)), "V9")] {
        let c = Confirming::new(&project);
        let commit = git::head(c.0.path());
        let receipt = Receipt { commit, dirty: true, command: reading_a_file(), evidence: Default::default(), coverage: None, lint, ..good_receipt() };
        receipt_files::save(c.0.path(), &receipt).unwrap();
        c.0.write("src/a.rs", "");
        assert_eq!(c.reviewed("verify", "{ level: Low, basis: confirmed, summary: src/old-api が違う, resolution: declined, reason: 意図 }").code, 0);
        assert_eq!(resolve_all(&c, "verify"), format!("V2・V3・V6・V10・V7・{eighth}・V5・V4"));
    }
}
