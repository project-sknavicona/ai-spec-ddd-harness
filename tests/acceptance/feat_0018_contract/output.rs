//! 出力の形：JSON・引数の誤り・コードに左右されないこと・切らずに出すこと。

use sdh::foundation::domain::json::{JsonValue, compact};
use sdh::foundation::domain::json_read;

use super::listed::{DOMAIN, MODEL, POLESTARS, TRANSLATED, flow, long_feature, project, touching_feature};
use super::{EXAMPLE, ORDER, raw, run, text};
use crate::support::{Output, Workspace};

/// JSON の配列の要素。
fn elements(output: &Output) -> Vec<JsonValue> {
    assert_eq!(output.code, 0);
    json_read::parse(&output.stdout).unwrap().as_array().unwrap().to_vec()
}

fn keys(value: &JsonValue) -> Vec<&str> {
    let JsonValue::Object(items) = value else { panic!("オブジェクトではない：{value:?}") };
    items.iter().map(|(key, _)| key.as_str()).collect()
}

const KEYS: [&str; 19] = [
    "file",
    "in_field",
    "context",
    "layer",
    "context_title",
    "role",
    "layers",
    "upstream",
    "downstream",
    "laws",
    "aggregates",
    "value_objects",
    "events",
    "policies",
    "translations",
    "flows",
    "requirements",
    "polestars",
    "decisions",
];

#[test]
fn ac_0018_16_keys() {
    let output = run(&Workspace::from_case(EXAMPLE), &["--format", "json", ORDER, "nowhere.txt"]);
    let contracts = elements(&output);
    assert_eq!(contracts.iter().map(keys).collect::<Vec<_>>(), [KEYS, KEYS]);
    assert_eq!(contracts[1].get("in_field"), Some(&JsonValue::Bool(false)));
    assert_eq!(contracts[1].get("context"), Some(&JsonValue::str("")));
    for list in KEYS.into_iter().filter(|key| matches!(contracts[0].get(key), Some(JsonValue::Array(_)))) {
        assert_eq!(contracts[1].get(list), Some(&JsonValue::Array(vec![])), "{list}");
    }
    assert!(output.stdout.starts_with("[\n  {\n    \"file\": "));
    assert!(output.stdout.ends_with("\n]\n\n") && !output.stdout.ends_with("\n\n\n"));
}

#[test]
fn ac_0018_17_misuse() {
    let example = Workspace::from_case(EXAMPLE);
    let no_spec = Workspace::empty();
    for (w, args, reason) in [
        (&example, &[][..], "使い方: sdh contract"),
        (&example, &["--format", "xml", "src/a.go"], "--format は text か json です: xml"),
        (&example, &[ORDER, "../x"], "リポジトリの根の外のファイルです: ../x"),
        (&no_spec, &["a.go"], "spec/ がありません"),
    ] {
        let output = run(w, args);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert!(output.stderr.contains(reason), "{reason}");
    }
    assert_eq!(raw(&["--bogus"]).code, 2);
}

#[test]
fn ac_0018_18_absolute() {
    let w = Workspace::from_case(EXAMPLE);
    assert_eq!(text(&w, w.join(ORDER).to_str().unwrap()), text(&w, ORDER));
}

#[test]
fn ac_0018_19_code_ignored() {
    let w = Workspace::from_case(EXAMPLE);
    let before = text(&w, ORDER);
    w.write(ORDER, "func {{{ 構文の誤り");
    assert_eq!(text(&w, ORDER), before);
    w.remove(ORDER);
    assert_eq!(text(&w, ORDER), before);
}

#[test]
fn ac_0018_27_command_full() {
    let w = project("").with("spec/features/FEAT-0001.yaml", &long_feature(60)).on_disk();
    let shown = text(&w, DOMAIN);
    println!("実際: 文字数={}", shown.chars().count());
    assert!(shown.chars().count() > 6000);
    assert_eq!((1..=60).filter(|i| shown.contains(&format!("REQ-0001-{i:02} "))).count(), 60);
    assert!(!shown.contains("長いので途中まで"));
}

#[test]
fn ac_0018_28_nested_keys() {
    let relations = format!("{TRANSLATED}  - {{ id: REL-0002, upstream: a, downstream: b2, pattern: conformist }}\n");
    let law = "format: sdh/laws@1\nlaws:\n  - { id: LAW-0001, title: t, rationale: r, forbid: { kind: relation, subject: { context: a }, predicate: depends_on } }\n";
    let decision = "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: t\nrelates_to: [Order]\nrejected:\n  - { option: o, reason: r }\n---\n";
    let w = project(&relations)
        .with("spec/laws.yaml", law)
        .with("spec/contexts/a/model.yaml", MODEL)
        .with("spec/flows/FLOW-0001.yaml", &flow(1, "支払い", "", "a"))
        .with("spec/features/FEAT-0001.yaml", &touching_feature())
        .with("spec/polestars.yaml", POLESTARS)
        .with("spec/decisions/ADR-0001.md", decision)
        .on_disk();
    let contract = elements(&run(&w, &["--format", "json", DOMAIN])).remove(0);
    let first = |value: &JsonValue, list: &str| value.get(list).and_then(JsonValue::as_array).unwrap_or_else(|| panic!("{list}")).first().unwrap().clone();
    for (list, want) in [
        ("upstream", &["context", "relation", "pattern", "carries"][..]),
        ("downstream", &["context", "relation", "pattern", "carries"]),
        ("laws", &["id", "title", "forbid", "rationale"]),
        ("aggregates", &["name", "states", "invariants"]),
        ("value_objects", &["name", "convention"]),
        ("policies", &["id", "text"]),
        ("translations", &["id", "relation", "value", "from", "to"]),
        ("flows", &["id", "title", "carries", "end_to_end"]),
        ("requirements", &["feature", "feature_title", "id", "ears", "acceptance"]),
        ("polestars", &["id", "text"]),
        ("decisions", &["id", "title", "at", "rejected"]),
    ] {
        let element = first(&contract, list);
        println!("実際: {list}={}", compact(&element));
        assert_eq!(keys(&element), want, "{list}");
    }
    for (list, inner, want) in [
        ("aggregates", "invariants", ["id", "text"]),
        ("flows", "end_to_end", ["id", "text"]),
        ("requirements", "acceptance", ["id", "text"]),
        ("decisions", "rejected", ["option", "reason"]),
    ] {
        assert_eq!(keys(&first(&first(&contract, list), inner)), want, "{inner}");
    }
    let polestar = first(&contract, "polestars");
    assert_eq!((polestar.get("id").unwrap().as_str(), polestar.get("text").unwrap().as_str()), (Some("集約"), Some("src/a/domain/order.go")));
    assert_eq!(first(&contract, "events"), JsonValue::str("Paid（公開・バージョン 2）"));
}
