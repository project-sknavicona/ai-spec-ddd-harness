//! 工程の順と、回数の目安による例外。審査・承認の状態と回数は、値で渡す。

use sdh::verdict::domain::confirmed::SignoffKind::{Approval, Examination};

use super::project::*;
use crate::support::Workspace;

const GLOSSARY: &str = "spec/strategic/glossary.yaml";
const MODEL: &str = "spec/contexts/a/model.yaml";
const CODE: &str = "src/a/x.go";

fn write_denied(w: &Workspace, path: &str, confirmed: &Confirmed) -> Option<String> {
    denied(&write_to(path).before(w, confirmed))
}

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
    let (w, confirmed) = (plain(), Confirmed::default().valid("field", Examination));
    assert_eq!(write_denied(&w, GLOSSARY, &confirmed), None);
    assert!(write_denied(&w, MODEL, &confirmed).unwrap().contains("strategy の審査が要ります"));
}

#[test]
fn ac_0017_17_stale() {
    let confirmed = Confirmed::default().stale("field", Examination, 1);
    assert!(write_denied(&plain(), GLOSSARY, &confirmed).unwrap().contains("field の審査が要ります（今は失効）"));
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
    let want = "src/a/x.go は検査範囲のコードですが、承認の有効な機能仕様がありません。先に機能仕様の承認を受けてください（sdh status）";
    assert_eq!(write_denied(&plain(), CODE, &Confirmed::default()).as_deref(), Some(want));
    // 機能仕様が 1 つも無ければ、確認が有効でも書けない
    assert_eq!(write_denied(&plain(), CODE, &Confirmed::default().valid("feature", Approval)).as_deref(), Some(want));
}

#[test]
fn ac_0017_20_approved() {
    assert_eq!(write_denied(&with_feature(), CODE, &Confirmed::default().valid("feature", Approval)), None);
}

/// 一人で通す条件を満たすかは審査・承認が決め、有効な審査として渡す。
#[test]
fn ac_0017_21_solo() {
    assert_eq!(write_denied(&with_feature(), CODE, &Confirmed::default().valid("feature", Examination)), None);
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
    let before = Confirmed::default().valid("field", Examination).valid("strategy", Examination).valid("model", Approval);
    assert_eq!(write_denied(&with_feature(), CODE, &before.stale("feature", Approval, 2)), None);
}

#[test]
fn ac_0017_46_fold_no_record() {
    let confirmed = Confirmed::default().stale("field", Examination, 2);
    assert!(write_denied(&plain(), MODEL, &confirmed).unwrap().contains("strategy の審査が要ります（今はまだ）"));
}

#[test]
fn ac_0017_48_no_code() {
    let w = plain();
    w.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n");
    assert_eq!(write_denied(&w, CODE, &Confirmed::default()), None);
}
