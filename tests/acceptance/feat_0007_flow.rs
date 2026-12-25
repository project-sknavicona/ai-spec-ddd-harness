//! FEAT-0007-FLOW の受入テスト：流れの検査。

use sdh::foundation::domain::json::{JsonValue, compact};
use sdh::specification::domain::flow::FlowSearch;
use sdh::verdict::domain::flow_calc::amount::{Amount, Rounding};
use sdh::verdict::domain::flow_calc::convention::{Convention, RoundingRule, overlaid};
use sdh::verdict::domain::flow_calc::route::{Route, RouteStep};
use sdh::verdict::domain::flow_calc::trial_input::{TrialRange, boundary_inputs};
use sdh::verdict::domain::report::Report;

use super::support::judging::{DetailTexts, Want, fact_ids, input_of, judged, judged_project, messages, of_law, unobserved_of};
use super::support::spec_project::SpecProject;

const MAP: &str = "spec/strategic/context-map.yaml";
const FLOW: &str = "spec/flows/FLOW-0001.yaml";
const COMPLETE: &str = "流れの宣言に漏れが無い";
const LINE_UP: &str = "rounding: half_up, applied_at: per_line";
const TOTAL_UP: &str = "rounding: half_up, applied_at: per_total";
const TOTAL_FLOOR: &str = "rounding: floor, applied_at: per_total";

fn model(context: &str) -> String {
    format!("spec/contexts/{context}/model.yaml")
}

/// 関係 1 つ。translations は、変換の一覧の中身。
fn relation(number: usize, upstream: &str, downstream: &str, translations: &str) -> String {
    format!(
        "  - {{ id: REL-{number:04}, upstream: {upstream}, downstream: {downstream}, pattern: customer-supplier, carries: [Money], rationale: r, translations: [{translations}] }}\n"
    )
}

/// Money の変換 1 つ。
fn translation(id: &str, source: &str, from: &str, to: &str) -> String {
    format!("{{ id: {id}, value: Money, source: {source}, from: {{ {from} }}, to: {{ {to} }}, rationale: r }}")
}

/// コンテキストごとに Money の規約を持つ案件。規約が空なら convention を書かない。Money の name は 4 行目。
fn project(contexts: &[(&str, &str)], relations: &[String]) -> SpecProject {
    let names: Vec<&str> = contexts.iter().map(|(name, _)| *name).collect();
    let listed: String = names.iter().map(|name| format!("  - name: {name}\n")).collect();
    let mut p = SpecProject::new()
        .with("spec/field.yaml", &format!("format: sdh/field@1\ncontexts: [{}]\nlaws: [FLOW-*, ROUTE-*]\n", names.join(", ")))
        .with(MAP, &format!("format: sdh/context-map@1\ncontexts:\n{listed}relations:\n{}", relations.concat()));
    for (name, convention) in contexts {
        let convention = if convention.is_empty() { String::new() } else { format!("    convention: {{ {convention} }}\n") };
        p = p.with(&model(name), &format!("format: sdh/model@1\ncontext: {name}\nvalue_objects:\n  - name: Money\n{convention}"));
    }
    p
}

fn with_laws(p: SpecProject, laws: &str) -> SpecProject {
    p.replacing("spec/field.yaml", "[FLOW-*, ROUTE-*]", laws)
}

/// Money を運ぶ流れ。steps は (コンテキスト, via)。通しの約束があれば 6 行目から後に書く。
fn with_flow(p: SpecProject, steps: &[(&str, &str)], tolerance: Option<&str>, rest: &str) -> SpecProject {
    let step = |(context, via): &(&str, &str)| if via.is_empty() { format!("{{ context: {context} }}") } else { format!("{{ context: {context}, via: {via} }}") };
    let steps = steps.iter().map(step).collect::<Vec<_>>().join(", ");
    let promise = tolerance.map(|t| format!("end_to_end:\n  - {{ id: E2E-0001, statement: s, tolerance: {t}, rationale: r }}\n")).unwrap_or_default();
    p.with(FLOW, &format!("format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\nsteps: [{steps}]\n{promise}{rest}"))
}

const THREE: [(&str, &str); 3] = [("ordering", ""), ("payment", "REL-0001"), ("settlement", "REL-0002")];

/// 注文から決済、精算へ順に運ぶ FLOW-0001。payment の規約を変えられる。
fn order_flow(payment: &str, source: &str, tolerance: &str, rest: &str) -> SpecProject {
    let relations = [
        relation(1, "ordering", "payment", &translation("TR-0001", source, LINE_UP, payment)),
        relation(2, "payment", "settlement", &translation("TR-0002", source, payment, TOTAL_FLOOR)),
    ];
    let p = project(&[("ordering", LINE_UP), ("payment", payment), ("settlement", TOTAL_FLOOR)], &relations);
    with_flow(p, &THREE, Some(tolerance), rest)
}

/// 反例の無い、2 ステップの流れ。
fn quiet_flow(tolerance: Option<&str>, rest: &str) -> SpecProject {
    let p = project(&[("a", TOTAL_FLOOR), ("b", TOTAL_FLOOR)], &[relation(1, "a", "b", "")]);
    with_flow(p, &[("a", ""), ("b", "REL-0001")], tolerance, rest)
}

fn is_clean(report: &Report) -> bool {
    report.findings.is_empty()
}

fn yen(value: f64) -> Amount {
    Amount::from_f64(value)
}

fn rule(convention: &[(&str, &str)]) -> RoundingRule {
    RoundingRule::of(&keys(convention)).unwrap()
}

fn keys(convention: &[(&str, &str)]) -> Convention {
    convention.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn numbers(amounts: &[Amount]) -> Vec<f64> {
    amounts.iter().map(|a| a.to_f64()).collect()
}

fn at(file: &str, line: usize) -> String {
    format!("{file}:{line}")
}

#[test]
fn ac_0007_01_translation_differs_from_the_model() {
    let p = project(
        &[("ordering", LINE_UP), ("payment", TOTAL_UP)],
        &[relation(1, "ordering", "payment", &translation("TR-0001", "raw", "applied_at: per_total", TOTAL_UP))],
    );
    let report = judged_project(&p);
    let found = of_law(&report, "FLOW-PAIR");
    assert_eq!(messages(&report, "FLOW-PAIR"), ["TR-0001 の from（applied_at: per_total）が、ordering の Money の規約（applied_at: per_line）と違います"]);
    assert_eq!((found[0].severity.name(), found[0].degree), ("error", 1.0));
    assert_eq!(found[0].trace, [at(MAP, 6), at(&model("ordering"), 4)]);
}

#[test]
fn ac_0007_02_same_values() {
    let sides = "rounding: \" half_up \", applied_at: per_line, tz: JST";
    let p = project(&[("ordering", LINE_UP), ("payment", LINE_UP)], &[relation(1, "ordering", "payment", &translation("TR-0001", "raw", sides, sides))]);
    assert_eq!(of_law(&judged_project(&p), "FLOW-PAIR").len(), 0);
}

#[test]
fn ac_0007_03_model_without_a_convention() {
    let p = project(&[("ordering", LINE_UP), ("payment", "")], &[relation(1, "ordering", "payment", &translation("TR-0001", "raw", LINE_UP, LINE_UP))]);
    let report = judged_project(&p);
    assert!(is_clean(&report));
    let found = unobserved_of(&report, "FLOW-PAIR");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].what.as_str(), found[0].reason.as_str()), ("TR-0001 の to の照合（FLOW-PAIR）", "payment の Money に規約（convention）が無い"));
}

/// payment から settlement への関係 REL-0002 だけ、変換を変えられる流れ。
fn second_step(payment: &str, settlement: &str, second: &str) -> SpecProject {
    let p = project(
        &[("ordering", payment), ("payment", payment), ("settlement", settlement)],
        &[relation(1, "ordering", "payment", ""), relation(2, "payment", "settlement", second)],
    );
    with_flow(p, &THREE, None, "")
}

#[test]
fn ac_0007_04_no_translation() {
    let report = judged_project(&second_step("rounding: half_up", "rounding: floor", ""));
    assert_eq!(
        messages(&report, "FLOW-UNTRANSLATED"),
        ["FLOW-0001 の payment → settlement で、Money の規約（rounding: half_up → rounding: floor）が変わるのに、関係 REL-0002 に変換がありません"]
    );
    assert_eq!(of_law(&report, "FLOW-UNTRANSLATED")[0].severity.name(), "error");
}

#[test]
fn ac_0007_05_translation_of_some_keys() {
    let only_rounding = judged_project(&second_step(LINE_UP, TOTAL_FLOOR, &translation("TR-0002", "raw", "", "rounding: floor")));
    let found = messages(&only_rounding, "FLOW-UNTRANSLATED");
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("（applied_at: per_line → applied_at: per_total）") && found[0].ends_with("変換 TR-0002 に書かれていません"));
    let both = judged_project(&second_step(LINE_UP, TOTAL_FLOOR, &translation("TR-0002", "raw", "", TOTAL_FLOOR)));
    assert_eq!(of_law(&both, "FLOW-UNTRANSLATED").len(), 0);
}

#[test]
fn ac_0007_06_steps_that_cannot_be_compared() {
    let p = project(
        &[("ordering", LINE_UP), ("payment", ""), ("settlement", LINE_UP)],
        &[relation(1, "ordering", "payment", ""), relation(2, "payment", "settlement", "")],
    );
    let report = judged_project(&with_flow(p, &THREE, None, ""));
    assert!(is_clean(&report));
    let found = unobserved_of(&report, "FLOW-UNTRANSLATED");
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|u| u.what.ends_with("（FLOW-UNTRANSLATED）")));
    assert!(found[0].what.contains("ordering → payment") && found[1].what.contains("payment → settlement"));
}

/// REL-0001 に、渡した変換だけを持つ案件。
fn translations(list: &[String]) -> SpecProject {
    project(&[("a", LINE_UP), ("b", TOTAL_UP)], &[relation(1, "a", "b", &list.join(", "))])
}

#[test]
fn ac_0007_07_conflicting_translations() {
    let p = translations(&[translation("TR-0001", "raw", LINE_UP, TOTAL_UP), translation("TR-0009", "upstream", LINE_UP, TOTAL_UP)]);
    let report = judged_project(&p);
    assert_eq!(messages(&report, "ROUTE-DECL"), ["関係 REL-0001 に、Money の変換 TR-0001 と TR-0009 が、互いに違う内容で宣言されています"]);
    let found = of_law(&report, "ROUTE-DECL")[0];
    assert_eq!((found.severity.name(), found.gap.name()), ("error", "route-gap"));
}

#[test]
fn ac_0007_08_when_two_translations_are_the_same() {
    let list = |second_from: &str| {
        [
            translation("TR-0001", "raw", LINE_UP, TOTAL_UP),
            translation("TR-0002", "raw", second_from, TOTAL_UP).replace("rationale: r", "rationale: another"),
            translation("TR-0003", "upstream", "", "").replace("value: Money", "value: Tax"),
        ]
    };
    for (second_from, want) in [(LINE_UP, 0), ("rounding: half_up, applied_at: per_line, tz: JST", 1), ("rounding: half_up, applied_at: \"per_line \"", 1)] {
        assert_eq!(of_law(&judged_project(&translations(&list(second_from))), "ROUTE-DECL").len(), want, "{second_from}");
    }
    // 空文字の規約も、書いていないこととは違う（0.9.19 と違う動き）
    let empty = [translation("TR-0001", "raw", "tz: \"\"", TOTAL_UP), translation("TR-0002", "raw", "unit: JPY", TOTAL_UP)];
    assert_eq!(of_law(&judged_project(&translations(&empty)), "ROUTE-DECL").len(), 1);
}

#[test]
fn ac_0007_09_rounding_modes() {
    let cases = [
        ("half_up", 100.5, 101.0),
        ("half_up", 100.4999, 100.0),
        ("half_up", -100.5, -101.0),
        ("half_even", 100.5, 100.0),
        ("half_even", 101.5, 102.0),
        ("half_even", 100.5001, 101.0),
        ("floor", 100.9, 100.0),
        ("floor", -100.1, -101.0),
        ("ceil", 100.1, 101.0),
        ("ceil", -100.9, -100.0),
        ("truncate", -100.9, -100.0),
    ];
    for (mode, value, want) in cases {
        let rounded = yen(value).round(0, Rounding::from_name(mode).unwrap());
        println!("実際: {mode} {value}={rounded}");
        assert_eq!(rounded, yen(want));
    }
}

#[test]
fn ac_0007_10_scale() {
    for (value, scale, mode, want) in [(1.005, 2, "half_up", 1.01), (1.0049, 2, "half_up", 1.0), (1.2345, 4, "floor", 1.2345)] {
        let rounded = yen(value).round(scale, Rounding::from_name(mode).unwrap());
        println!("実際: {value}={rounded}");
        assert_eq!(rounded, yen(want));
    }
}

#[test]
fn ac_0007_11_when_the_rounding_is_applied() {
    let lines = [yen(100.5), yen(100.5)];
    let total = |applied_at: &[(&str, &str)]| rule(&[&[("rounding", "half_up"), ("scale", "0")], applied_at].concat()).total(&lines);
    let totals = [total(&[("applied_at", "per_line")]), total(&[("applied_at", "per_total")]), total(&[])];
    println!("実際: 合計={totals:?}");
    assert_eq!(numbers(&totals), [202.0, 201.0, 201.0]);
}

#[test]
fn ac_0007_12_source_of_a_translation() {
    let end = |from_lines: bool| {
        let first = RouteStep { rule: rule(&[("rounding", "half_up"), ("applied_at", "per_line")]), from_lines: true };
        let last = RouteStep { rule: rule(&[("rounding", "floor"), ("applied_at", "per_total")]), from_lines };
        *Route { steps: vec![first, last] }.values(&[yen(100.5)]).last().unwrap()
    };
    println!("実際: raw={} upstream={}", end(true), end(false));
    assert_eq!((end(true), end(false)), (yen(100.0), yen(101.0)));
    // 変換の source が、上の 2 つのどちらの計算になるか。差が 0 でない入力があるのは raw だけ
    let translated = |source: &str| translation("TR-0001", source, LINE_UP, TOTAL_FLOOR);
    for (translations, want) in [(translated("raw"), 1), (translated("upstream"), 0), (String::new(), 0)] {
        let p = project(&[("a", LINE_UP), ("b", TOTAL_FLOOR)], &[relation(1, "a", "b", &translations)]);
        let report = judged_project(&with_flow(p, &[("a", ""), ("b", "REL-0001")], Some("0"), ""));
        let found = of_law(&report, "FLOW-THROUGH");
        assert_eq!(found.len(), want, "{translations}");
        for f in found {
            assert_eq!(compact(f.counterexample.as_ref().unwrap()), r#"{"a":101,"b":100,"lines":[100.5]}"#);
        }
    }
}

#[test]
fn ac_0007_13_translation_over_the_model() {
    let merged = overlaid(&keys(&[("rounding", "floor"), ("scale", "0"), ("applied_at", "per_total")]), &keys(&[("rounding", "ceil")]));
    assert_eq!(merged, keys(&[("rounding", "ceil"), ("scale", "0"), ("applied_at", "per_total")]));
    let route = Route { steps: vec![RouteStep { rule: RoundingRule::of(&merged).unwrap(), from_lines: true }] };
    let values = route.values(&[yen(100.1), yen(100.1)]);
    println!("実際: 値={values:?}");
    assert_eq!(numbers(&values), [201.0]);
}

#[test]
fn ac_0007_14_counterexample() {
    let report = judged_project(&order_flow(TOTAL_UP, "raw", "0", ""));
    assert_eq!(report.findings.iter().filter(|f| f.severity.name() == "error").count(), 1);
    let found = of_law(&report, "FLOW-THROUGH")[0];
    assert_eq!(found.message, "FLOW-0001 の通しの約束 E2E-0001（ずれ 0 以内）が成り立ちません。ordering が 101、settlement が 100 です");
    assert_eq!(compact(found.counterexample.as_ref().unwrap()), r#"{"lines":[100.5],"ordering":101,"payment":101,"settlement":100}"#);
    assert_eq!((found.degree, found.strength.name()), (5.0, "verified"));
}

#[test]
fn ac_0007_15_tolerance() {
    for (tolerance, want) in [("5", 0), ("4", 1)] {
        assert_eq!(of_law(&judged_project(&order_flow(TOTAL_UP, "raw", tolerance, "")), "FLOW-THROUGH").len(), want, "{tolerance}");
    }
}

#[test]
fn ac_0007_16_promise_holds() {
    let report = judged_project(&order_flow(TOTAL_UP, "upstream", "0", "search: { trials: 2000 }\n"));
    assert_eq!(of_law(&report, "FLOW-THROUGH").len(), 0);
    assert_eq!(report.verdict.name(), "pass_with_boundary");
    let tried = "FLOW-0001 の E2E-0001（FLOW-THROUGH）は、境目の値 55 組と、種 42・明細 1〜20 件・0.01〜1,000,000・2000 通り で試し、反例なし";
    for want in [COMPLETE, tried] {
        assert!(report.assumptions.iter().any(|a| a == want), "{want}");
    }
}

#[test]
fn ac_0007_17_conventions_that_cannot_be_calculated() {
    let cases = [
        ("applied_at: per_total", "payment：端数処理（rounding）が書かれていない"),
        ("rounding: bankers", "payment：端数処理 \"bankers\" は計算できない"),
        ("rounding: floor, applied_at: per_day", "payment：丸める時点 \"per_day\" は計算できない"),
        ("rounding: floor, scale: 5", "payment：桁 \"5\" は計算できない（0〜4）"),
        ("rounding: floor, scale: x", "payment：桁 \"x\" は計算できない（0〜4）"),
    ];
    let unit = "単位が JPY から USD に変わる（単位の換算は、このバージョンでは計算できない）";
    let in_yen = |p: SpecProject| p.replacing(&model("ordering"), LINE_UP, &format!("{LINE_UP}, unit: JPY"));
    let projects = cases.map(|(payment, reason)| (order_flow(payment, "raw", "0", ""), reason));
    for (p, reason) in projects.into_iter().chain([(in_yen(order_flow("rounding: floor, unit: USD", "raw", "0", "")), unit)]) {
        let report = judged_project(&p);
        assert_eq!(of_law(&report, "FLOW-THROUGH").len(), 0);
        let found = unobserved_of(&report, "FLOW-THROUGH");
        assert_eq!(found.iter().map(|u| (u.what.as_str(), u.reason.as_str())).collect::<Vec<_>>(), [("FLOW-0001 の計算（FLOW-THROUGH）", reason)]);
    }
}

#[test]
fn ac_0007_18_pairs_are_compared_without_calculation() {
    let p = project(
        &[("a", "rounding: bankers"), ("b", "rounding: floor")],
        &[relation(1, "a", "b", &translation("TR-0001", "raw", "rounding: half_up", "rounding: floor"))],
    );
    let report = judged_project(&with_flow(p, &[("a", ""), ("b", "REL-0001")], Some("0"), ""));
    assert_eq!(messages(&report, "FLOW-PAIR"), ["TR-0001 の from（rounding: half_up）が、a の Money の規約（rounding: bankers）と違います"]);
}

#[test]
fn ac_0007_19_flow_of_a_digest() {
    let digest = "algorithm: sha256, newline: lf";
    let p = project(&[("a", digest), ("b", digest)], &[relation(1, "a", "b", "")]);
    let report = judged_project(&with_flow(p, &[("a", ""), ("b", "REL-0001")], Some("0"), ""));
    assert_eq!(of_law(&report, "FLOW-THROUGH").len(), 0);
    let found = unobserved_of(&report, "FLOW-THROUGH");
    assert_eq!(found.len(), 1);
    assert!(found[0].reason.contains("端数処理（rounding）が書かれていない"));
}

#[test]
fn ac_0007_20_boundary_values() {
    let inputs: Vec<Vec<f64>> = boundary_inputs([0]).iter().map(|lines| numbers(lines)).collect();
    println!("実際: 桁 0={inputs:?}");
    let singles: Vec<f64> = inputs.iter().filter(|lines| lines.len() == 1).map(|lines| lines[0]).collect();
    assert_eq!(singles, [100.0001, 100.4999, 100.5, 100.5001, 100.9999]);
    let count = |n: usize| inputs.iter().filter(|lines| lines.len() == n).count();
    assert_eq!((count(1), count(2), count(3), inputs.len()), (5, 15, 35, 55));
    let two = boundary_inputs([0, 2]);
    println!("実際: 桁 0 と 2={} 組、最後={:?}", two.len(), two.last());
    assert_eq!((two.len(), numbers(two.last().unwrap())), (219, vec![100.9999; 3]));
    assert_eq!(boundary_inputs([4]).len(), 0);
}

#[test]
fn ac_0007_21_first_counterexample() {
    let p = project(&[("a", LINE_UP), ("b", TOTAL_UP)], &[relation(1, "a", "b", &translation("TR-0001", "raw", LINE_UP, TOTAL_UP))]);
    let report = judged_project(&with_flow(p, &[("a", ""), ("b", "REL-0001")], Some("0"), ""));
    let counterexample = of_law(&report, "FLOW-THROUGH")[0].counterexample.clone().unwrap();
    assert_eq!(counterexample.get("lines").map(compact).unwrap(), "[100.0001,100.4999]");
}

#[test]
fn ac_0007_22_random_inputs() {
    let range = TrialRange::default().overridden(Some(&FlowSearch { trials: 3, ..FlowSearch::default() }));
    let inputs = range.inputs();
    println!("実際: 件数={:?} 1 件目={:?}", inputs.iter().map(Vec::len).collect::<Vec<_>>(), inputs.iter().map(|lines| lines[0]).collect::<Vec<_>>());
    assert_eq!(inputs.iter().map(Vec::len).collect::<Vec<_>>(), [14, 11, 12]);
    assert_eq!(inputs.iter().map(|lines| lines[0]).collect::<Vec<_>>(), [yen(268922.92), yen(55839.9), yen(965122.64)]);
    assert!(inputs.iter().flatten().all(|v| Amount::from_cents(v.cents()) == *v));
    assert_eq!(range.inputs(), inputs);
}

/// 反例の無い流れの、試した入力の範囲を書いた仮定。
fn tried_range(field: &str, flow: &str) -> String {
    let line = |search: &str| if search.is_empty() { String::new() } else { format!("search: {search}\n") };
    let p = quiet_flow(Some("0"), &line(flow));
    let p = p.replacing("spec/field.yaml", "laws: [FLOW-*, ROUTE-*]\n", &format!("laws: [FLOW-*, ROUTE-*]\n{}", line(field)));
    let report = judged_project(&p);
    assert!(is_clean(&report));
    report.assumptions.iter().find(|a| a.contains("FLOW-THROUGH")).unwrap().clone()
}

#[test]
fn ac_0007_23_search_range() {
    let written = tried_range("{ seed: 7, trials: 100 }", "{ trials: 50, max_lines: 5 }");
    assert!(written.contains("種 7・明細 1〜5 件・0.01〜1,000,000・50 通り"));
    assert!(tried_range("", "").contains("種 42・明細 1〜20 件・0.01〜1,000,000・10000 通り"));
}

#[test]
fn ac_0007_24_smallest_over_largest() {
    assert!(tried_range("{ min_lines: 30 }", "").contains("明細 30〜30 件"));
    assert!(tried_range("{ min_lines: 30 }", "{ min_lines: 5 }").contains("明細 5〜30 件"));
    assert!(tried_range("{ min_value: 500 }", "{ max_value: 100 }").contains("500〜100"));
    let field = FlowSearch { min_value: 500.0, ..FlowSearch::default() };
    let flow = FlowSearch { max_value: 100.0, trials: 50, ..FlowSearch::default() };
    let inputs = TrialRange::default().overridden(Some(&field)).overridden(Some(&flow)).inputs();
    println!("実際: 値={:?}", inputs[0]);
    assert!(inputs.iter().flatten().all(|v| *v == yen(500.0)));
}

/// 2 つの経路で結果が違う案件。直接の関係 REL-0003 は、上流の値を丸める。
fn two_routes() -> SpecProject {
    let relations = [
        relation(1, "ordering", "payment", &translation("TR-0001", "raw", LINE_UP, TOTAL_UP)),
        relation(2, "payment", "settlement", &translation("TR-0002", "raw", TOTAL_UP, TOTAL_FLOOR)),
        relation(3, "ordering", "settlement", &translation("TR-0003", "upstream", LINE_UP, TOTAL_FLOOR)),
    ];
    project(&[("ordering", LINE_UP), ("payment", TOTAL_UP), ("settlement", TOTAL_FLOOR)], &relations)
}

#[test]
fn ac_0007_25_routes_that_disagree() {
    let report = judged_project(&two_routes());
    let want = "ordering から settlement への Money は、経由する経路によって結果が変わります（ordering→payment→settlement で 100、ordering→settlement で 101）";
    assert_eq!(messages(&report, "ROUTE-CONSISTENT"), [want]);
    let counterexample = of_law(&report, "ROUTE-CONSISTENT")[0].counterexample.clone().unwrap();
    assert_eq!(counterexample.get("lines").map(compact).unwrap(), "[100.5]");
    let paths = counterexample.get("paths").and_then(JsonValue::as_array).unwrap();
    let path = |i: usize| (paths[i].get("route").and_then(JsonValue::as_str).unwrap(), paths[i].get("value").and_then(JsonValue::as_f64).unwrap());
    assert_eq!(paths.len(), 2);
    assert_eq!((path(0), path(1)), (("ordering→payment→settlement", 100.0), ("ordering→settlement", 101.0)));
}

#[test]
fn ac_0007_26_routes_that_agree() {
    let same = "rounding: floor, scale: 0";
    let relations = [relation(1, "s", "m", ""), relation(2, "m", "t", ""), relation(3, "s", "t", "")];
    let report = judged_project(&project(&[("s", same), ("m", same), ("t", same)], &relations));
    assert!(is_clean(&report));
    assert_eq!(report.assumptions.iter().filter(|a| a.contains("2 本の経路（ROUTE-CONSISTENT）は、境目の値 55 組と、")).count(), 1);
}

#[test]
fn ac_0007_27_too_many_routes() {
    let judge_routes = |count: usize| {
        let middles: Vec<String> = (1..=count).map(|i| format!("m{i}")).collect();
        let contexts: Vec<(&str, &str)> = ["s", "t"].into_iter().chain(middles.iter().map(String::as_str)).map(|name| (name, TOTAL_FLOOR)).collect();
        let relations: Vec<String> =
            middles.iter().enumerate().flat_map(|(i, m)| [relation(2 * i + 1, "s", m, ""), relation(2 * i + 2, m, "t", "")]).collect();
        let search = "laws: [FLOW-*, ROUTE-*]\nsearch: { trials: 10 }\n";
        judged_project(&project(&contexts, &relations).replacing("spec/field.yaml", "laws: [FLOW-*, ROUTE-*]\n", search))
    };
    let calculated = judge_routes(64);
    assert!(calculated.unobserved.is_empty());
    assert_eq!(calculated.assumptions.iter().filter(|a| a.contains("64 本の経路（ROUTE-CONSISTENT）")).count(), 1);
    let given_up = judge_routes(65);
    assert!(is_clean(&given_up) && !given_up.assumptions.iter().any(|a| a.contains("ROUTE-CONSISTENT")));
    let found: Vec<(&str, &str)> = given_up.unobserved.iter().map(|u| (u.what.as_str(), u.reason.as_str())).collect();
    assert_eq!(found, [("s から t への Money の経路（ROUTE-CONSISTENT）", "経路が 64 本を超える")]);
}

#[test]
fn ac_0007_28_single_route() {
    let one = project(&[("a", LINE_UP), ("b", TOTAL_FLOOR)], &[relation(1, "a", "b", "")]);
    let tax = relation(2, "a", "b", "").replace("[Money]", "[Tax]");
    let mut two_values = project(&[("a", LINE_UP), ("b", TOTAL_FLOOR)], &[relation(1, "a", "b", ""), tax]);
    for name in ["a", "b"] {
        two_values = two_values.replacing(&model(name), "  - name: Money\n", "  - name: Tax\n    convention: { rounding: floor }\n  - name: Money\n");
    }
    for p in [one, two_values] {
        let report = judged_project(&with_laws(p, "[ROUTE-CONSISTENT]"));
        assert!(is_clean(&report) && report.unobserved.is_empty() && report.assumptions.is_empty());
    }
}

#[test]
fn ac_0007_29_assumption_of_declared_flows() {
    let report = judged_project(&with_laws(quiet_flow(None, ""), "[FLOW-*]"));
    assert_eq!((report.assumptions.as_slice(), report.verdict.name()), (&[COMPLETE.to_string()][..], "pass_with_boundary"));
    let report = judged_project(&with_laws(quiet_flow(None, ""), "[FLOW-THROUGH]"));
    assert_eq!((report.assumptions.len(), report.verdict.name()), (0, "pass"));
}

#[test]
fn ac_0007_30_assumption_with_a_counterexample() {
    let cases = [(order_flow(TOTAL_UP, "raw", "0", ""), "[FLOW-THROUGH]", "FLOW-THROUGH"), (two_routes(), "[ROUTE-*]", "ROUTE-CONSISTENT")];
    for (p, laws, law) in cases {
        let report = judged_project(&with_laws(p, laws));
        assert_eq!(of_law(&report, law).len(), 1);
        assert_eq!(report.assumptions, [COMPLETE]);
    }
}

#[test]
fn ac_0007_31_routes_that_cannot_be_calculated() {
    for (middle, reason) in [("rounding: bankers", "m：端数処理 \"bankers\" は計算できない"), ("", "m の Money に規約（convention）が無い")] {
        let relations = [relation(1, "s", "t", ""), relation(2, "s", "m", ""), relation(3, "m", "t", "")];
        let report = judged_project(&project(&[("s", TOTAL_FLOOR), ("m", middle), ("t", TOTAL_FLOOR)], &relations));
        assert_eq!(of_law(&report, "ROUTE-CONSISTENT").len(), 0);
        let found: Vec<(&str, &str)> = unobserved_of(&report, "ROUTE-CONSISTENT").iter().map(|u| (u.what.as_str(), u.reason.as_str())).collect();
        assert_eq!(found, [("s から t への Money の経路（ROUTE-CONSISTENT）", reason)]);
    }
}

#[test]
fn ac_0007_32_text_of_every_finding() {
    let texts = DetailTexts::read("FEAT-0007-FLOW");
    // (案件, 法則, 選ぶ文, メッセージの値, 問いの値, gap, degree, 位置, 根拠の観測事実の述語と主語)
    type Subjects = &'static [(&'static str, &'static str)];
    let check = |p: &SpecProject, law: &'static str, part: &str, message: &[&str], question: &[&str], gap, degree, trace: &[String], facts: Subjects| {
        let input = input_of(p);
        let mut ids: Vec<String> = facts.iter().flat_map(|(predicate, subject)| fact_ids(&input, predicate, subject)).collect();
        ids.sort();
        let (message, question) = texts.text(law, part, message, question);
        Want { law, gap, severity: "error", degree, message, question, trace: trace.to_vec(), facts: ids }.check(&judged(&input));
    };

    let pair = project(&[("a", LINE_UP), ("b", TOTAL_UP)], &[relation(1, "a", "b", &translation("TR-0001", "raw", TOTAL_FLOOR, TOTAL_UP))]);
    let values = ["TR-0001", "from", "applied_at: per_total, rounding: floor", "a", "Money", "applied_at: per_line, rounding: half_up"];
    let facts: Subjects = &[("translates", "TR-0001"), ("has_convention", "a.Money")];
    check(&pair, "FLOW-PAIR", "", &values, &[], "path-gap", 2.0, &[at(MAP, 6), at(&model("a"), 4)], facts);

    let step = |translations: &str| {
        let p = project(&[("a", LINE_UP), ("b", TOTAL_FLOOR)], &[relation(1, "a", "b", translations)]);
        with_flow(p, &[("a", ""), ("b", "REL-0001")], None, "")
    };
    let trace = [at(FLOW, 2), at(MAP, 6)];
    let facts: Subjects = &[("carries_through", "FLOW-0001"), ("has_convention", "a.Money"), ("has_convention", "b.Money")];
    let values = ["FLOW-0001", "a", "b", "Money", "applied_at: per_line", "applied_at: per_total", "TR-0001"];
    let part = step(&translation("TR-0001", "raw", "", "rounding: floor"));
    check(&part, "FLOW-UNTRANSLATED", "に書かれていません", &values, &["a", "b", "Money"], "path-gap", 1.0, &trace, facts);
    let values = ["FLOW-0001", "a", "b", "Money", "applied_at: per_line, rounding: half_up", "applied_at: per_total, rounding: floor", "REL-0001"];
    check(&step(""), "FLOW-UNTRANSLATED", "に変換がありません", &values, &["a", "b", "Money"], "path-gap", 2.0, &trace, facts);

    let twice = translations(&[translation("TR-0001", "raw", LINE_UP, TOTAL_UP), translation("TR-0009", "upstream", LINE_UP, TOTAL_UP)]);
    let values = ["REL-0001", "Money", "TR-0001", "TR-0009"];
    let facts: Subjects = &[("translates", "TR-0001"), ("translates", "TR-0009")];
    check(&twice, "ROUTE-DECL", "", &values, &[], "route-gap", 1.0, &[at(MAP, 6), at(MAP, 6)], facts);

    // 明細を 1 件だけにすると、試した入力の差の最大は 3 件の境目の入力で決まり、手で計算できる：
    // 100.5〜100.9999 の 3 件は、a が 303、b が 301（100.5 が 3 件）なので 2
    let p = project(&[("a", LINE_UP), ("b", TOTAL_FLOOR)], &[relation(1, "a", "b", &translation("TR-0001", "raw", LINE_UP, TOTAL_FLOOR))]);
    let through = with_flow(p, &[("a", ""), ("b", "REL-0001")], Some("0"), "search: { max_lines: 1 }\n");
    let values = ["FLOW-0001", "E2E-0001", "0", "a", "101", "b", "100"];
    let facts: Subjects = &[("carries_through", "FLOW-0001"), ("promises", "FLOW-0001"), ("has_convention", "a.Money"), ("has_convention", "b.Money")];
    check(&through, "FLOW-THROUGH", "", &values, &["b", "a"], "path-gap", 2.0, &[at(FLOW, 2), at(FLOW, 7)], facts);

    // s は値を変えない（桁 4）ので、2 つの経路の差は m の切り捨てだけで決まり、明細 1 件では 1 円に届かない
    let exact = "rounding: floor, scale: 4";
    let relations = [relation(1, "s", "t", ""), relation(2, "s", "m", ""), relation(3, "m", "t", "")];
    let p = project(&[("s", exact), ("m", "rounding: floor"), ("t", exact)], &relations);
    let routes = p.replacing("spec/field.yaml", "laws: [FLOW-*, ROUTE-*]\n", "laws: [FLOW-*, ROUTE-*]\nsearch: { max_lines: 1 }\n");
    // 経路は見つけた順。境目の入力の最初の 100.0001 で差が出る。差の最大は 100.9999 の 0.9999（3 件では 302.9997 と 302）
    let values = ["s", "t", "Money", "s→t", "100.0001、s→m→t で 100"];
    let facts: Subjects = &[("has_convention", "s.Money"), ("has_convention", "m.Money"), ("has_convention", "t.Money")];
    let trace = [at(MAP, 7), at(MAP, 8), at(MAP, 9)];
    let filled = |t: &str| t.replace("、…", "");
    let input = input_of(&routes);
    let (message, question) = texts.text("ROUTE-CONSISTENT", "", &values, &["t", "Money"]);
    let mut ids: Vec<String> = facts.iter().flat_map(|(predicate, subject)| fact_ids(&input, predicate, subject)).collect();
    ids.sort();
    Want { law: "ROUTE-CONSISTENT", gap: "route-gap", severity: "error", degree: 0.9999, message: filled(&message), question, trace: trace.to_vec(), facts: ids }
        .check(&judged(&input));

    assert!(texts.unused().is_empty(), "案件の無い文：{:?}", texts.unused());
}
