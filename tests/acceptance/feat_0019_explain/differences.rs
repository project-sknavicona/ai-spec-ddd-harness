//! 前回の記録か、変更要求を書く前のコミットとの違い。

use sdh::confirmation::domain::signoff::RecordedFile;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

use super::pages::{Viewed, has, part_of, text};
use crate::support::confirming::{APPROVER, AUTHOR, Confirming, MODEL, change, full_project};

const AT: &str = "2026-02-03T04:05:06Z";
/// 理由の違う不変条件を 3 つ持つ model.yaml。
const INVARIANTS: &str = "format: sdh/model@1
context: main
aggregates:
  - name: Loan
    invariants:
      - { id: INV-0001, statement: 返却日は貸出日より後, rationale: 台帳の決まり }
      - { id: INV-0002, statement: 延長は 1 回まで, rationale: 待つ人がいる }
      - { id: INV-0003, statement: 貸出は 5 冊まで, rationale: 棚の量 }
value_objects:
  - { name: Money }
";
const CHANGE: &str = "spec/changes/CHG-0001.yaml";

#[test]
fn ac_0019_20_shows_what_changed_since_approval() {
    let c = Confirming::new(&full_project().with(MODEL, INVARIANTS));
    c.confirmed(&["field", "strategy"]).signed(SignoffKind::Approval, "model", APPROVER, AT);
    c.replace(MODEL, "      - { id: INV-0001, statement: 返却日は貸出日より後, rationale: 台帳の決まり }\n", "");
    c.replace(MODEL, "延長は 1 回まで", "延長は 2 回まで");
    c.replace(MODEL, "value_objects:\n", "      - { id: INV-0004, statement: 予約は 3 冊まで, rationale: 利用者の求め }\nvalue_objects:\n");
    let v = Viewed::new(&c);
    let page = v.all_decisions();
    let model = text(part_of(&page, "model"));
    assert!(has(&model, "前回から変わったもの（追加した 1・変えた 1・削除した 1）"));
    let (_, changed) = model.split_once("前回から変わったもの（").unwrap();
    println!("実際: 前回から変わったもの（{changed}");
    let (added, rest) = changed.split_once("変えた不変条件").unwrap();
    let (updated, removed) = rest.split_once("削除した").unwrap();
    assert!(added.contains("INV-0004") && updated.contains("INV-0002") && removed.contains("INV-0001"));

    let full = v.full_text("model");
    let marked = |mark: &str, id: &str| {
        let found = full.split('<').any(|tag| tag.contains(&format!("data-d=\"{mark}\"")) && tag.contains(id));
        println!("実際: data-d=\"{mark}\" の {id}={found}");
        found
    };
    assert!(marked("add", "INV-0004"));
    assert!(marked("chg", "INV-0002"));
    assert!(has(&text(&full), "延長は 1 回まで"));
    assert!(has(&text(&full), "延長は 2 回まで"));
}

#[test]
fn ac_0019_21_change_is_compared_with_the_commit_before_it() {
    let c = Confirming::new(&full_project());
    c.commit("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: main\n    title: 貸出\n");
    let second = c.0.git(&["rev-parse", "HEAD"]);
    c.commit(CHANGE, &change("CHG-0001", "Loan", ""));
    c.commit("spec/observations/OBS-0002.yaml", "format: sdh/observation@1\nid: OBS-0002\ntitle: 別\nsource: 窓口\n");
    let head = c.0.git(&["rev-parse", "HEAD"]);
    c.0.write("spec/changes/CHG-0002.yaml", change("CHG-0002", "Loan", ""));
    let v = Viewed::new(&c);
    for (id, base) in [("CHG-0001", &second), ("CHG-0002", &head)] {
        let page = text(&v.change(id));
        println!("実際: {id} の変更の概要={}", summary(&page));
        assert!(summary(&page).contains(&format!("基点 {base} からの違いです")), "{id}");
    }
}

#[test]
fn ac_0019_22_says_why_nothing_is_compared() {
    let c = Confirming::new(&full_project());
    let mut record = c.signed(SignoffKind::Examination, "field", APPROVER, AT);
    for file in &mut record.files {
        file.blob = "0".repeat(40);
    }
    c.save(&record);
    let page = Viewed::new(&c).all_decisions();
    assert!(has(&text(part_of(&page, "model")), "比較する前回の記録がありません"));
    assert!(has(&text(part_of(&page, "field")), "前回の記録の中身を git から取り出せないので、比較できません"));
}

#[test]
fn ac_0019_23_recorded_path_cannot_leave_the_folder() {
    let c = Confirming::new(&full_project());
    let mut record = c.signed(SignoffKind::Examination, "field", APPROVER, AT);
    let blob = record.files[0].blob.clone();
    record.files.push(RecordedFile { path: "../../escaped.txt".into(), blob });
    c.save(&record);
    c.replace("spec/field.yaml", "contexts: [main]\n", "contexts: [main] # 対象\n");
    let page = Viewed::new(&c).all_decisions();
    // 比較まで進んだことを確かめてから、外に書いていないことを見る
    assert!(has(&text(part_of(&page, "field")), "前回から変わったもの（追加した"));
    let temp = std::env::temp_dir();
    let outside = [temp.join("escaped.txt"), temp.join("../escaped.txt"), c.0.join("../escaped.txt"), c.0.join("../../escaped.txt")];
    let made: Vec<_> = outside.iter().filter(|path| path.exists()).collect();
    println!("実際: できた escaped.txt={made:?}");
    assert!(made.is_empty());
}

#[test]
fn ac_0019_55_expired_change_is_compared_with_the_approval() {
    let c = Confirming::new(&full_project());
    c.commit(CHANGE, &change("CHG-0001", "Loan", ""));
    c.signed(SignoffKind::Approval, "change:CHG-0001", APPROVER, AT);
    c.commit_as(AUTHOR);
    c.replace(CHANGE, "rationale: r\n", "rationale: 窓口の求めが増えた\n");
    assert_eq!(c.state("change:CHG-0001").status, SignoffStatus::Stale, "前提の状態");
    let page = text(&Viewed::new(&c).change("CHG-0001"));
    println!("実際: 変更の概要={}", summary(&page));
    assert!(summary(&page).contains(&format!("前回の承認（{AT}）の記録からの違いです")));
    // 書く前のコミットと比べると、変更要求の全体が「追加した」になる
    let (_, added) = summary(&page).split_once("追加した：").unwrap();
    assert!(!added.split("変えた：").next().unwrap().contains("変更要求 CHG-0001"));
    assert!(has(&page, "窓口の求めが増えた"));
}

#[test]
fn ac_0019_56_change_in_first_commit_has_no_base() {
    let c = Confirming::new(&full_project().with(CHANGE, &change("CHG-0001", "Loan", "")));
    let page = text(&Viewed::new(&c).change("CHG-0001"));
    assert!(has(&page, "変える前のコミットを git から取り出せないので、比較できません"));
}

#[test]
fn ac_0019_57_expired_by_previous_stage() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy"]);
    c.replace("spec/field.yaml", "contexts: [main]\n", "contexts: [main] # 対象\n");
    let page = Viewed::new(&c).all_decisions();
    let want = "この工程の内容は、前回の審査・承認のときから変わっていません。前の工程（field）の審査が有効でなくなったため、確認し直しになっています。";
    assert!(has(&text(part_of(&page, "strategy")), want));
}

#[test]
fn ac_0019_58_change_page_has_summary() {
    let c = Confirming::new(&full_project());
    let first = c.0.git(&["rev-parse", "HEAD"]);
    c.commit(CHANGE, &change("CHG-0001", "Loan", ""));
    let page = text(&Viewed::new(&c).change("CHG-0001"));
    println!("実際: 変更の概要={}", summary(&page));
    assert!(page.replacen(summary(&page), "", 1).contains("OBS-0001"), "変更要求の内容（出典）が無い");
    for want in [first.as_str(), "追加した：", "変えた：", "削除した："] {
        assert!(summary(&page).contains(want), "「{want}」が無い");
    }
}

/// 「変更の概要」の見出しから、削除したものの行まで。
fn summary(page: &str) -> &str {
    let start = page.rfind("変更の概要").expect("変更の概要が無い");
    let rest = &page[start..];
    let end = rest.char_indices().nth(400).map_or(rest.len(), |(at, _)| at);
    &rest[..end]
}
