//! まだ無い名前を保留しているときの、審査・承認。

use crate::support::Output;
use crate::support::confirming::*;
use crate::support::planned::*;

const AT: &str = "2026-01-01T09:00:00Z";

/// 未観測の節に出た、保留した指摘の行。
fn shown(output: &Output) -> Vec<&str> {
    let (_, section) = output.stdout.split_once("\n■ 未観測").expect("未観測の節が無い");
    let section = section.split("\n■ ").next().unwrap();
    section.lines().filter(|line| line.contains("まだ無い名前なので保留した")).collect()
}

/// want のそれぞれを含む行が 1 つずつあり、ほかの行は無い。
fn has_each(lines: &[&str], want: &[&str]) -> bool {
    lines.len() == want.len() && want.iter().all(|w| lines.iter().filter(|line| line.contains(w)).count() == 1)
}

fn refused_errors(output: &Output) -> Vec<&str> {
    output.stdout.lines().filter(|line| line.starts_with("  [エラー] ")).collect()
}

#[test]
fn ac_0012_83_planned() {
    let c = Confirming::new(&with_purchase(with_coupon(with_customer_id(ordering()))));
    c.confirmed(&["field"]);
    let output = c.run(APPROVER, &["examine", "strategy", "-y"], &reasons());
    assert_eq!(output.code, 0);
    assert!(has_each(&shown(&output), &["値オブジェクト \"CustomerId\" は、どのモデルにもありません（SPEC-ID）", "集約 Coupon", "code_name Purchase"]));

    let names = ["値オブジェクト CustomerId に当たる型", "集約 Coupon", "code_name Purchase"];
    c.replace(ORDERING_MODEL, "root: Coupon }\n", "root: Coupon }\nvalue_objects:\n  - { name: CustomerId }\n");
    c.commit_as(AUTHOR);
    for name in ["model", "feature"] {
        let output = c.run(APPROVER, &["approve", name, "-y"], &reasons());
        assert_eq!(output.code, 0);
        assert!(has_each(&shown(&output), &names));
    }

    c.receipt(&[("0001-01", "pass")], false);
    let refused = c.run(APPROVER, &["approve", "verify", "-y"], &reasons());
    assert_eq!(refused.code, 1);
    assert!(refused.stdout.contains("verify に関わるエラーが 3 件あります。直してから確認してください"));
    assert!(has_each(&refused_errors(&refused), &names));
}

#[test]
fn ac_0012_84_planned_fold() {
    let c = Confirming::new(&with_customer_id(ordering()));
    c.confirmed(&["field"]);
    for _ in 0..2 {
        c.signed(own_kind("strategy"), "strategy", APPROVER, AT);
    }
    c.0.write(MAP, c.0.read(MAP) + "# 変更\n");
    c.commit_as(AUTHOR);
    assert_eq!(deferred(&report_of(c.0.path())).len(), 1);
    let before = c.records();
    let output = c.run(APPROVER, &["approve", "model", "-y"], &reasons());
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("model に関わるエラーが 1 件あります。直してから確認してください"));
    let lines = refused_errors(&output);
    assert!(lines.len() == 1 && lines[0].contains("SPEC-ID") && lines[0].contains("CustomerId"));
    // まとめる前の工程の記録も、書き換えない
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0012_85_planned_change() {
    let c = Confirming::new(&with_coupon(ordering()).with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Coupon", "story: STORY-0001\n")));
    c.confirmed(&["field"]);
    assert_eq!(deferred(&report_of(c.0.path())).len(), 1);
    let output = c.run(APPROVER, &["approve", "change:CHG-0001", "-y"], &reasons());
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("change:CHG-0001 に関わるエラーが 1 件あります。直してから確認してください"));
    assert!(has_each(&refused_errors(&output), &["MODEL-CODE-NAME"]) && refused_errors(&output)[0].contains("Coupon"));
}

#[test]
fn ac_0012_86_planned_verify() {
    let c = Confirming::new(&with_coupon(ordering()));
    c.confirmed(&["field", "strategy", "model"]);
    for _ in 0..2 {
        c.signed(own_kind("feature"), "feature", APPROVER, AT);
    }
    c.0.write(FEATURE, c.0.read(FEATURE) + "# 変更\n");
    c.commit_as(AUTHOR);
    c.receipt(&[("0001-01", "pass")], false);
    assert_eq!(deferred(&report_of(c.0.path())).len(), 1);
    let before = c.records();
    let output = c.run(APPROVER, &["approve", "verify", "-y"], &reasons());
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("verify に関わるエラーが 1 件あります。直してから確認してください"));
    assert!(has_each(&refused_errors(&output), &["MODEL-CODE-NAME"]) && refused_errors(&output)[0].contains("Coupon"));
    assert_eq!(c.records(), before);
}
