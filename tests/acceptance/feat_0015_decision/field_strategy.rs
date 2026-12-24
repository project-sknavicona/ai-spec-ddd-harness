//! 検査範囲と戦略設計の要判断事項。

use sdh::verdict::domain::input::VisualFileCount;

use super::super::support::code_project::{FIELD_FILE, MAP_FILE};
use super::super::support::judging::input_of;
use super::super::support::spec_project::SpecProject;
use super::example::{
    BOUNDARIES, CLEAN_MAP, GLOSSARY, PLACE, TERMS, clean_field, clean_map, field_keys, flow, strategy_keys,
    translated, unrelated,
};
use super::{evidence, items, keys, keys_of, only, points, points_of};

#[test]
fn ac_0015_06_field() {
    let include = |patterns: &str| field_keys("include: [src/**]", &format!("include: [{patterns}]"));
    assert_eq!(include("src/**, tools/**"), ["F1:field-scope"]);
    assert_eq!(include("src/**, '*/tools'"), [""; 0]);
    let anywhere = clean_field()
        .replacing(FIELD_FILE, "match: \"src/main/domain/**\"", "match: \"*/domain/**\"")
        .replacing(FIELD_FILE, "include: [src/**]", "include: [src/**, tools/**]");
    assert_eq!(points(&anywhere, "field"), []);
}

#[test]
fn ac_0015_07_field() {
    let of = |second: &str| {
        let place = |context: &str| format!("    - {{ match: \"src/{context}/**\", context: {context}, layer: domain }}\n");
        let project = clean_field().replacing(FIELD_FILE, PLACE, &(place("a") + &place(second)));
        keys(&points(&project.replacing(FIELD_FILE, "contexts: [main]", "contexts: [a, b]"), "field"))
    };
    assert_eq!(of("c"), ["F2:field-row-b", "F2:field-row-c"]);
    assert_eq!(of("b"), [""; 0]);
}

#[test]
fn ac_0015_08_field() {
    let place = |path: &str, layer: &str| format!("    - {{ match: \"{path}\", context: main, layer: {layer} }}\n");
    let (one, two, other) = (place("src/main/domain/**", "domain"), place("src/main/infra/**", "infra"), place("lib/**", "domain"));
    let of = |places: &[&str]| keys_of(&points(&clean_field().replacing(FIELD_FILE, PLACE, &places.concat()), "field"), "F3");
    assert_eq!(of(&[&one, &two, &other]), ["F3:field-map-3"]);
    assert_eq!(of(&[&one, &other]), [""; 0]);
    assert_eq!(of(&[&one, &two, &other, &place("old/**", "domain")]), [""; 0]);
}

#[test]
fn ac_0015_09_field() {
    let readers = |by: &str| {
        let list = format!("readers: [{{ lang: go, by: {by} }}, {{ lang: python, by: {by} }}]");
        clean_field().replacing(FIELD_FILE, "readers: []", &list)
    };
    let read = points(&readers("visual"), "field");
    assert_eq!((keys(&read), items(&read[0])), (vec!["F4:field-reader-go".to_string()], vec!["go", "python"]));
    assert_eq!(evidence(&read[0], "目視の結果"), Some("まだありません（.sdh/visual/ に無い）"));
    let mut input = input_of(&readers("visual"));
    input.observed.visual_files = vec![VisualFileCount { path: ".sdh/visual/a.ndjson".into(), entries: 3 }];
    assert_eq!(evidence(&points_of(&input, "field")[0], "目視の結果"), Some(".sdh/visual/a.ndjson（記録 3 件）"));
    assert_eq!(points(&readers("telescope"), "field"), []);
}

#[test]
fn ac_0015_10_field() {
    assert_eq!(field_keys("laws: [builtin/*]", "laws: [project/*]"), ["F5:field-laws"]);
    assert_eq!(field_keys("laws: [builtin/*]", "laws: [project/*, builtin/FLOW-THROUGH]"), [""; 0]);
}

#[test]
fn ac_0015_11_field() {
    assert_eq!(field_keys("out_of_field: []", "out_of_field: [{ item: x, reason: r }, { item: y, reason: r }]"), ["F6:field-out"]);
    assert_eq!(points(&clean_field(), "field"), []);
}

#[test]
fn ac_0015_12_field() {
    let items = format!("out_of_field: [{{ item: {}, reason: r }}, {{ item: {}, reason: r }}]", "あ".repeat(200), "あ".repeat(201));
    assert_eq!(field_keys("out_of_field: []", &items), ["F6:field-out", "F7:field-out-2"]);
}

#[test]
fn ac_0015_13_field() {
    let without = || clean_field().replacing(FIELD_FILE, "external_contracts: []\n", "");
    assert_eq!(keys(&points(&without(), "field")), ["F8:field-uses"]);
    assert_eq!(points(&clean_field(), "field"), []);
    let external = "format: sdh/context-map@1\ncontexts:\n  - { name: main }\n  - { name: pay, external: { provider: p } }\n";
    assert_eq!(points(&without().with(MAP_FILE, external), "field"), []);
}

#[test]
fn ac_0015_14_field() {
    let used = |second: &str| {
        let contracts = format!("external_contracts: [{{ name: x, kind: api, provider: p, contexts: [main] }}, {{ name: y, kind: api, provider: p{second} }}]");
        points(&clean_field().replacing(FIELD_FILE, "external_contracts: []", &contracts), "field")
    };
    let unused = used("");
    assert_eq!((keys(&unused), items(&unused[0])), (vec!["F9:field-uses".to_string()], vec!["y"]));
    assert_eq!(used(", contexts: [main]"), []);
}

#[test]
fn ac_0015_15_strategy() {
    assert_eq!(strategy_keys(&unrelated()), ["S1:cm-map", BOUNDARIES]);
    assert_eq!(strategy_keys(&unrelated().replacing(MAP_FILE, "  - { name: b }\n", "")), [BOUNDARIES]);
}

#[test]
fn ac_0015_16_strategy() {
    let project = clean_map().replacing(MAP_FILE, "  - { name: b }\n", "  - { name: b }\n  - { name: c }\n");
    assert_eq!(strategy_keys(&project), ["S2:cm-ctx-c", BOUNDARIES]);
}

#[test]
fn ac_0015_17_strategy() {
    let changed = points(&translated("{ rounding: floor, unit: yen }", "{ rounding: half_up }"), "strategy");
    assert_eq!(keys(&changed), ["S3:tr-TR-0001", BOUNDARIES]);
    let want = [("rounding", "floor → half_up"), ("unit", "yen → ―"), ("理由", "r")];
    assert_eq!(changed[0].evidence, want.map(|(name, value)| (name.to_string(), value.to_string())));
    assert_eq!(strategy_keys(&translated("{ rounding: floor }", "{ rounding: floor }")), [BOUNDARIES]);
}

#[test]
fn ac_0015_18_strategy() {
    let project = flow(clean_map(), "FLOW-0001", &["a", "b"], &[("E2E-0001", "監査の求め")]);
    let project = flow(project, "FLOW-0002", &["a", "b"], &[("E2E-0002", "監査の求め"), ("E2E-0003", "監査の求め"), ("E2E-0004", "別の理由")]);
    let found = points(&project, "strategy");
    assert_eq!(keys(&found), ["S4:sec-e2e-FLOW-0001", "S4:sec-e2e-FLOW-0002", BOUNDARIES]);
    assert_eq!((found[0].items.len(), found[1].items.len()), (3, 1));
    assert_eq!(strategy_keys(&flow(clean_map(), "FLOW-0001", &["a", "b"], &[])), [BOUNDARIES]);
}

#[test]
fn ac_0015_19_strategy() {
    let project = flow(flow(clean_map(), "FLOW-0001", &["a", "a"], &[]), "FLOW-0002", &[], &[]);
    let found = points(&project, "strategy");
    assert_eq!(keys(&found), ["S5:sheet-flows", BOUNDARIES]);
    assert_eq!(items(&found[0]), ["FLOW-0001：流れ", "FLOW-0002：流れ"]);
    assert_eq!(strategy_keys(&flow(clean_map(), "FLOW-0001", &["a", "b"], &[])), [BOUNDARIES]);
}

#[test]
fn ac_0015_20_strategy() {
    assert_eq!(strategy_keys(&clean_map().with(GLOSSARY, TERMS)), ["S6:term-注文", BOUNDARIES]);
    let one = "format: sdh/glossary@1\nterms:\n  - { term: 注文, meanings: [{ context: a, definition: d }] }\n";
    assert_eq!(strategy_keys(&clean_map().with(GLOSSARY, one)), [BOUNDARIES]);
}

#[test]
fn ac_0015_21_strategy() {
    let found = points(&clean_map(), "strategy");
    assert_eq!(keys(&found), [BOUNDARIES]);
    assert_eq!(evidence(&found[0], "コンテキスト"), Some("注文（a）・b"));
    assert_eq!(evidence(&found[0], "関係（値を渡す向き）"), Some("REL-0001：注文（a） → b"));
}

/// 両方向の関係では、理由か、原文のコメントを根拠に出す。
#[test]
fn mutual_relations_are_shown_with_their_reason() {
    let back = "  # 返金のため\n  - id: REL-0002\n    upstream: b\n    downstream: a\n    pattern: customer-supplier\n    carries: [Money]\n";
    let mutual = SpecProject::new().with(MAP_FILE, &format!("{CLEAN_MAP}{back}"));
    let evidence = |project: &SpecProject| only(&points(project, "strategy"), "S7").evidence.clone();
    let found = evidence(&mutual);
    assert_eq!(found[2], ("両方向の関係の、原文のコメント（関係の直前に書かれたもの）".to_string(), "REL-0002：返金のため".to_string()));
    assert!(found[3].0.contains("関係の理由（rationale）が書かれていないので"));
    assert_eq!(found[3].1, "注文（a） ⇄ b");
    let explained = evidence(&mutual.replacing(MAP_FILE, "    upstream: b\n", "    upstream: b\n    rationale: 返金\n"));
    assert_eq!(explained.len(), 3);
    assert!(explained[2].0.contains("上の関係の理由で、そうする訳を確認する"));
}

#[test]
fn ac_0015_22_strategy() {
    let found = points(&clean_map().replacing(MAP_FILE, "background: b\n", ""), "strategy");
    assert_eq!(keys(&found), ["S8:cm-why", BOUNDARIES]);
    assert!(found[0].title.starts_with("このシステムの作る背景が、"));
    assert_eq!(strategy_keys(&clean_map()), [BOUNDARIES]);
}

#[test]
fn ac_0015_23_strategy() {
    assert_eq!(strategy_keys(&clean_map().replacing(MAP_FILE, "public_contracts: []\n", "")), ["S9:sec-public", BOUNDARIES]);
    assert_eq!(strategy_keys(&clean_map()), [BOUNDARIES]);
}
