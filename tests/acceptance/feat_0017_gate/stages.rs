//! 工程の順と、回数の目安による例外。
//! 規則の場合分けは、審査・承認の状態と回数を値で渡して確かめる。本物の記録からその値を求める所は、入口から呼んで確かめる。

use sdh::specification::domain::bundle::Stage;
use sdh::verdict::domain::confirmed::SignoffKind::{Approval, Examination};

use super::project::*;
use crate::feat_0012_signoff::solo::SOLO;
use crate::support::confirming::{APPROVER, AUTHOR, Confirming, FEATURE, full_project, own_kind, reasons};
use crate::support::spec_project::HARNESS;
use crate::support::{Workspace, enter};

const GLOSSARY: &str = "spec/strategic/glossary.yaml";
const MODEL: &str = "spec/contexts/a/model.yaml";
const CODE: &str = "src/a/x.go";
/// feature より前の工程。
const BEFORE_FEATURE: [&str; 3] = ["field", "strategy", "model"];

/// ファイルの末尾にコメントを足して、コミットする。
fn change(c: &Confirming, path: &str) {
    c.commit(path, &(c.0.read(path) + "# 変更\n"));
}

fn write_denied(w: &Workspace, path: &str, confirmed: &Confirmed) -> Option<String> {
    denied(&write_to(path).before(w, confirmed))
}

/// 本物の記録のある案件で、入口から実行の前のフックを呼ぶ。
fn denied_by_entry(c: &Confirming, path: &str) -> Option<String> {
    let output = enter(&["hook", "pre-tool-use"], &write_to(path).json(c.0.path()));
    println!("実際: {path} への書き込み={output:?}");
    denied(&output)
}

const NO_APPROVED_FEATURE: &str =
    "src/a/x.go は検査範囲のコードですが、承認の有効な機能仕様がありません。先に機能仕様の承認を受けてください（sdh status）";

#[test]
fn ac_0017_15_needs() {
    let w = plain();
    for (path, need) in [
        (GLOSSARY, "field の審査"),
        ("spec/flows/FLOW-0001-A.yaml", "field の審査"),
        (MODEL, "strategy の審査"),
        ("spec/laws.yaml", "strategy の審査"),
        ("spec/polestars.yaml", "strategy の審査"),
        ("spec/features/FEAT-0001-A.yaml", "model の承認"),
    ] {
        let want = format!("{path} を書く前に、{need}が要ります（今はまだ）。sdh status で確認してください");
        assert_eq!(write_denied(&w, path, &Confirmed::default()), Some(want));
    }
}

#[test]
fn ac_0017_16_valid() {
    let c = Confirming::new(&full_project());
    assert!(denied_by_entry(&c, GLOSSARY).unwrap().contains("field の審査が要ります（今はまだ）"));
    c.confirmed(&["field"]);
    assert_eq!(denied_by_entry(&c, GLOSSARY), None);
    assert!(denied_by_entry(&c, MODEL).unwrap().contains("strategy の審査が要ります（今はまだ）"));
}

#[test]
fn ac_0017_17_stale() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    change(&c, "spec/field.yaml");
    assert_eq!(c.rounds(Stage::Field), 1);
    assert!(denied_by_entry(&c, GLOSSARY).unwrap().contains("field の審査が要ります（今は失効）"));
}

#[test]
fn ac_0017_18_always_writable() {
    let w = plain();
    for path in [
        "spec/strategic/context-map.yaml",
        "spec/field.yaml",
        "spec/harness.yaml",
        "spec/operations.yaml",
        "spec/changes/CHG-0001-A.yaml",
        "spec/decisions/ADR-0001-A.md",
        "spec/detail/a.md",
        "spec/observations/OBS-0001-A.yaml",
    ] {
        assert_eq!(write_denied(&w, path, &Confirmed::default()), None, "{path}");
    }
}

#[test]
fn ac_0017_19_no_feature() {
    let want = NO_APPROVED_FEATURE;
    assert_eq!(write_denied(&plain(), CODE, &Confirmed::default()).as_deref(), Some(want));
    // 機能仕様が 1 つも無ければ、確認が有効でも書けない
    assert_eq!(write_denied(&plain(), CODE, &Confirmed::default().valid("feature", Approval)).as_deref(), Some(want));
}

#[test]
fn ac_0017_20_approved() {
    let c = Confirming::new(&full_project());
    c.confirmed(&BEFORE_FEATURE);
    assert_eq!(denied_by_entry(&c, CODE).as_deref(), Some(NO_APPROVED_FEATURE));
    c.signed(Approval, "feature", APPROVER, "2026-01-02T00:00:00Z");
    assert_eq!(denied_by_entry(&c, CODE), None);
}

#[test]
fn ac_0017_21_solo() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", SOLO));
    c.confirmed(&BEFORE_FEATURE);
    assert_eq!(c.reviewed("feature", "").code, 0);
    assert_eq!(c.run(AUTHOR, &["examine", "feature", "-y"], &reasons()).code, 0);
    assert!(c.exists("spec/examinations/feature.yaml") && !c.exists("spec/approvals/feature.yaml"));
    assert_eq!(denied_by_entry(&c, CODE), None);
    // 一人で通す条件が無ければ、同じ審査の記録では書けない
    c.0.write("spec/harness.yaml", HARNESS);
    assert_eq!(denied_by_entry(&c, CODE).as_deref(), Some(NO_APPROVED_FEATURE));
}

#[test]
fn ac_0017_22_outside() {
    let w = plain();
    w.write("spec/field.yaml", format!("{FIELD}  exclude: [src/gen/**]\n"));
    assert_eq!(write_denied(&w, "src/gen/x.go", &Confirmed::default()), None);
    assert_eq!(write_denied(&w, "docs/a.md", &Confirmed::default()), None);
    assert!(write_denied(&w, CODE, &Confirmed::default()).is_some());
}

/// field を rounds 回確認した後に field.yaml を変えた状態。strategy も、前の工程が失効したので失効する。
fn field_changed(rounds: i64) -> Confirmed {
    Confirmed::default().stale("field", Examination, rounds).stale("strategy", Examination, 1)
}

#[test]
fn ac_0017_23_at_limit() {
    assert_eq!(write_denied(&plain(), MODEL, &field_changed(2)), None);
}

#[test]
fn ac_0017_24_below_limit() {
    assert!(write_denied(&plain(), MODEL, &field_changed(1)).is_some());
}

/// 見直しで回数が 0 に戻ることは、審査・承認のテストで確かめる。
#[test]
fn ac_0017_25_restarted() {
    assert!(write_denied(&plain(), MODEL, &field_changed(0)).is_some());
}

#[test]
fn ac_0017_26_code_fold() {
    let feature_changed = |times: i64| {
        let c = Confirming::new(&full_project());
        c.confirmed(&BEFORE_FEATURE);
        for _ in 0..times {
            c.signed(own_kind("feature"), "feature", APPROVER, "2026-01-02T00:00:00Z");
        }
        change(&c, FEATURE);
        assert_eq!(c.rounds(Stage::Feature), times);
        assert!(BEFORE_FEATURE.iter().all(|name| c.is_valid(name)) && !c.is_valid("feature"));
        c
    };
    assert_eq!(denied_by_entry(&feature_changed(2), CODE), None);
    // 目安の 2 回に届かなければ、まとめられない
    assert_eq!(denied_by_entry(&feature_changed(1), CODE).as_deref(), Some(NO_APPROVED_FEATURE));
}

#[test]
fn ac_0017_46_fold_no_record() {
    let c = Confirming::new(&full_project());
    for _ in 0..2 {
        c.signed(Examination, "field", AUTHOR, "2026-01-02T00:00:00Z");
    }
    change(&c, "spec/field.yaml");
    assert_eq!(c.rounds(Stage::Field), 2);
    assert!(denied_by_entry(&c, MODEL).unwrap().contains("strategy の審査が要ります（今はまだ）"));
}

#[test]
fn ac_0017_48_no_code() {
    let w = plain();
    w.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n");
    assert_eq!(write_denied(&w, CODE, &Confirmed::default()), None);
}
