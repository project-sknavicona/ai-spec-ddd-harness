//! まだ無い名前の保留：書く工程の前はエラーにせず、未観測にする。

use sdh::foundation::domain::json::JsonValue;
use sdh::verdict::domain::confirmed::SignoffKind;
use sdh::verdict::domain::impact::origin::ImpactOrigin;

use crate::feat_0012_signoff::solo::SOLO;
use crate::support::confirming::*;
use crate::support::judging::{checked, listed, of_law};
use crate::support::planned::*;
use crate::support::spec_project::SpecProject;

const RECORD: &str = "spec/examinations/field.yaml";

/// まだ無い名前のある 3 つ：carries の CustomerId・集約 Coupon・code_name の Purchase。
fn three() -> SpecProject {
    with_purchase(with_coupon(with_customer_id(ordering())))
}

fn text<'a>(value: &'a JsonValue, key: &str) -> &'a str {
    value.get(key).and_then(JsonValue::as_str).unwrap_or_default()
}

#[test]
fn ac_0006_68_types_that_are_not_written_yet() {
    let p = || with_purchase(with_coupon(ordering())).replacing(ORDERING_MODEL, "root: Coupon }\n", "root: Coupon }\nvalue_objects:\n  - { name: Money }\n");
    let errors = missing(&report_of(Confirming::new(&p()).0.path()));
    assert_eq!(errors.len(), 3);
    assert!(errors.contains(&format!("{ORDERING_MODEL}:5 集約 Coupon に当たる型（またはプログラム）が、ordering のコードにありません（MODEL-CODE-NAME）")));

    let valid = Confirming::new(&p());
    valid.confirmed(&["field"]);
    let stale = Confirming::new(&p());
    stale.confirmed(&["field"]);
    stale.0.write(FIELD, stale.0.read(FIELD) + "# 変更\n");
    let unreadable = Confirming::new(&p());
    unreadable.0.write(RECORD, "at: [\n");
    assert!(valid.is_valid("field") && !stale.is_valid("field") && !unreadable.is_valid("field"));
    for c in [valid, stale, unreadable] {
        let (code, json) = checked(c.0.path());
        assert_eq!((code, text(&json, "verdict")), (0, "pass_with_boundary"));
        assert!(!listed(&json, "findings").iter().any(|f| text(f, "law").ends_with("-CODE-NAME")));
        let mut found = deferred(&report_of(c.0.path()));
        found.sort();
        let mut want = errors.clone();
        want.sort();
        assert_eq!(found, want);
        let shown: Vec<&str> = listed(&json, "unobserved").iter().map(|u| text(u, "what")).collect();
        assert!(want.iter().all(|what| shown.contains(&what.as_str())));
    }
}

#[test]
fn ac_0006_69_value_objects_that_are_not_written_yet() {
    let unknown = "carries: [CustomerId]\n  - { id: REL-0002, upstream: nowhere, downstream: billing, pattern: customer-supplier, rationale: r }\n";
    let p = with_customer_id(ordering())
        .replacing(MAP, "carries: [CustomerId]\n", unknown)
        .with("spec/flows/FLOW-0001.yaml", "format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: CustomerId\nsteps: [{ context: ordering }]\n");
    let c = Confirming::new(&p);
    c.confirmed(&["field", "strategy"]);
    c.0.write(MAP, c.0.read(MAP) + "# 変更\n");
    let report = report_of(c.0.path());
    let message = "値オブジェクト \"CustomerId\" は、どのモデルにもありません（SPEC-ID）";
    assert_eq!(deferred(&report), [format!("spec/flows/FLOW-0001.yaml:2 {message}"), format!("{MAP}:6 {message}")]);
    let found: Vec<&str> = of_law(&report, "SPEC-ID").iter().map(|f| f.message.as_str()).collect();
    assert_eq!(found, ["コンテキスト \"nowhere\" は context-map.yaml にありません"]);
}

#[test]
fn ac_0006_70_names_that_are_due() {
    let laws = |found: Vec<String>| {
        let mut laws: Vec<String> = found.iter().map(|f| f.rsplit_once('（').unwrap().1.trim_end_matches('）').to_string()).collect();
        laws.sort();
        laws
    };
    let result = |confirm: &dyn Fn(&Confirming)| {
        let c = Confirming::new(&three().with("spec/harness.yaml", SOLO));
        confirm(&c);
        let report = report_of(c.0.path());
        (laws(missing(&report)), laws(deferred(&report)))
    };
    let all = ["GLOSSARY-CODE-NAME", "MODEL-CODE-NAME", "SPEC-ID"].map(String::from).to_vec();
    let to_strategy = |c: &Confirming| {
        c.confirmed(&["field", "strategy"]);
    };
    assert_eq!(result(&to_strategy), (all[2..].to_vec(), all[..2].to_vec()));
    assert_eq!(result(&confirm_to_feature), (all.clone(), vec![]));
    let solo = |c: &Confirming| {
        c.confirmed(&["field", "strategy", "model"]).signed(SignoffKind::Examination, "feature", AUTHOR, "2026-01-01T09:00:00Z");
        assert!(c.is_valid("feature"));
    };
    assert_eq!(result(&solo), (all, vec![]));
}

#[test]
fn ac_0006_71_project_without_records() {
    let report = report_of(Confirming::new(&three()).0.path());
    assert_eq!((missing(&report).len(), deferred(&report).len()), (3, 0));
}

#[test]
fn ac_0006_72_programs_that_are_not_written_yet() {
    let rule = "layer: domain }\n  names: [{ lang: netcobol, aggregate: Invoice, program: \"ZZZ*\" }]\n";
    let p = ordering()
        .replacing(FIELD, "lang: go", "lang: netcobol")
        .replacing(FIELD, "layer: domain }\n", rule)
        .replacing(ORDERING_MODEL, "{ name: Order, root: Order }", "{ name: Invoice, root: Invoice }")
        .replacing(GLOSSARY, "code_name: Order", "code_name: INV999")
        .touching("{ context: ordering, elements: [Invoice] }")
        .with("src/ordering/domain/INV001.cbl", "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. INV001.\n       PROCEDURE DIVISION.\n           GOBACK.\n");
    let c = Confirming::new(&p);
    c.confirmed(&["field"]);
    let names = |found: Vec<String>| (found.len(), found.iter().any(|f| f.contains("Invoice")), found.iter().any(|f| f.contains("INV999")));
    let before = report_of(c.0.path());
    assert_eq!((missing(&before).len(), names(deferred(&before))), (0, (2, true, true)));
    confirm_to_feature(&c);
    let after = report_of(c.0.path());
    assert_eq!((names(missing(&after)), deferred(&after).len()), ((2, true, true), 0));
}

#[test]
fn ac_0006_73_name_added_later() {
    let c = Confirming::new(&ordering());
    confirm_to_feature(&c);
    assert!(c.is_valid("feature") && missing(&report_of(c.0.path())).is_empty());
    c.replace(GLOSSARY, "terms:\n", &format!("terms:\n{PURCHASE}"));
    assert!(["strategy", "model", "feature"].iter().all(|name| !c.is_valid(name)));
    let report = report_of(c.0.path());
    assert_eq!((missing(&report).len(), deferred(&report).len()), (0, 1));
    assert!(deferred(&report)[0].contains("Purchase"));
}

#[test]
fn ac_0006_74_deferred_names_are_not_counted() {
    let message = "集約 Coupon に当たる型（またはプログラム）が、ordering のコードにありません";
    let waiver = format!("format: sdh/acceptances@1\nacceptances:\n  - {{ law: MODEL-CODE-NAME, at: \"{ORDERING_MODEL}:5\", message: \"{message}\", reason: r, by: a@example.com, on: \"2026-01-01\" }}\n");
    let p = with_coupon(ordering())
        .replacing(FIELD, "laws: [MODEL-CODE-NAME, GLOSSARY-CODE-NAME]", "laws: [POLESTAR-CLEAN, MODEL-CODE-NAME]")
        .with("spec/polestars.yaml", &format!("format: sdh/polestars@1\npolestars:\n  - {{ pattern: p, path: {ORDERING_MODEL} }}\n"))
        .with("spec/acceptances.yaml", &waiver)
        .with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Order", "story: STORY-0001\n"));
    // 記録が無ければ、手本コードのエラーにもなる。手本コードの指定が効いていることを確かめる
    let c = Confirming::new(&p);
    assert_eq!(of_law(&report_of(c.0.path()), "POLESTAR-CLEAN").len(), 1);
    c.confirmed(&["field"]);
    let report = report_of(c.0.path());
    assert_eq!((of_law(&report, "POLESTAR-CLEAN").len(), of_law(&report, "MODEL-CODE-NAME").len(), deferred(&report).len()), (0, 0, 1));
    assert!(report.findings.iter().all(|f| f.waiver.is_none()));
    let judged = c.with(|p| collector().judged(p.loaded, None));
    let impact = judged.impact(ImpactOrigin::Element("CHG-0001")).unwrap();
    println!("実際: 影響範囲={impact:#?}");
    assert!(impact.spec.iter().any(|x| x.contains("ordering")) && !impact.untraceable.iter().any(|u| u.contains("Coupon")));
    let output = c.run(AUTHOR, &["resolve", "change:CHG-0001"], "");
    assert!(output.code == 0 && !output.stdout.contains("Coupon"));
}
