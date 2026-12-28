//! 仕様から作る観測事実と、述語の一覧。

use std::collections::BTreeSet;

use super::observing::{A_AND_B, Observed, field, item, observed, project, telescope};

const MODEL: &str = "format: sdh/model@1
context: a
value_objects:
  - name: M
    convention: { unit: yen }
aggregates:
  - name: O
    root: O
    states: [n, d]
    terminal: [d]
    invariants:
      - { id: INV-0001, statement: s, rationale: r }
    commands:
      - { name: go, emits: [E], from: [n], to: d }
      - { name: nop }
events:
  - name: E
    version: 1
    fields:
      - { name: id, type: string }
  - name: F
    version: 1
policies:
  - { id: POL-0001, name: P, statement: s, order: { before: [x], after: [y] }, rationale: r }
";

const MAP: &str = "format: sdh/context-map@1
contexts:
  - name: a
    role: stellar-core
    layers: [domain]
  - name: b
relations:
  - id: REL-0001
    upstream: a
    downstream: b
    pattern: customer-supplier
    carries: [M]
    translations:
      - id: TRN-0001
        value: M
        source: raw
        from: { unit: yen }
        to: { unit: sen }
        rationale: r
";

const FLOW: &str = "format: sdh/flow@1
id: FLOW-0001
title: t
carries: M
steps:
  - { context: a, produces: E }
  - { context: b, via: REL-0001 }
end_to_end:
  - { id: E2E-0001, statement: s, tolerance: 0, rationale: r }
";

const FEATURE: &str = "format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: e, rationale: r }
acceptance:
  - { id: AC@0001-01-ONE, requirement: REQ-0001-01, given: g, when: w, then: t }
";

const MODEL_AT: &str = "spec/contexts/a/model.yaml";
const MAP_AT: &str = "spec/strategic/context-map.yaml";

fn see_spec(files: &[(&str, &str)]) -> Observed {
    let base = [(MODEL_AT, MODEL), (MAP_AT, MAP), ("spec/flows/FLOW-0001.yaml", FLOW), ("spec/features/FEAT-0001.yaml", FEATURE)];
    let w = project("format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\n", &base);
    for (path, content) in files {
        w.write(path, content);
    }
    observed(&w, &["--origin", "spec"])
}

#[test]
fn ac_0003_09_model() {
    let o = see_spec(&[]);
    o.expect("has_convention", "subject value", &[r#"a.M {"unit":"yen"}"#]);
    o.expect("is_aggregate", "subject", &["a.O"]);
    o.expect("has_states", "subject value", &[r#"a.O ["n","d"]"#]);
    o.expect("has_terminal_states", "subject value", &[r#"a.O ["d"]"#]);
    o.expect("has_invariant", "subject .id", &["a.O INV-0001"]);
    o.has("has_command", "subject name", "a.O go");
    o.expect("has_transition", "subject command context from to", &["a.O go a n d"]);
    o.has("is_event", "subject fields", r#"a.E ["id:string"]"#);
    o.expect("is_policy", "subject before after", &[r#"a.P ["x"] ["y"]"#]);
}

#[test]
fn ac_0003_10_map() {
    let o = see_spec(&[]);
    let keys = "subject axis target from_context to_context relation carries";
    o.expect("depends_on", keys, &[r#"b context a b a REL-0001 ["M"]"#]);
    let translation = r#"{"from":{"unit":"yen"},"relation":"REL-0001","source":"raw","to":{"unit":"sen"},"value":"M"}"#;
    o.expect("translates", "subject value", &[&format!("TRN-0001 {translation}")]);
    for (written, want) in [("", "null"), ("    carries: []\n", "[]")] {
        let map = MAP.split("    translations:").next().unwrap().replace("    carries: [M]\n", written);
        see_spec(&[(MAP_AT, &map)]).expect("depends_on", "carries", &[want]);
    }
}

#[test]
fn ac_0003_11_trace() {
    let o = see_spec(&[]);
    o.expect("carries_through", "subject .value steps", &[r#"FLOW-0001 M [{"context":"a","via":""},{"context":"b","via":"REL-0001"}]"#]);
    o.expect("promises", "subject value", &[r#"FLOW-0001 {"id":"E2E-0001","tolerance":0}"#]);
    o.expect("accepts", "subject feature requirement", &["AC@0001-01-ONE FEAT-0001 REQ-0001-01"]);
}

/// 出てきた述語ごとの「述語 kind axis value のキー」。
fn shapes(o: &Observed) -> BTreeSet<String> {
    let out = o.rows.iter().map(|row| ["predicate", "kind", "axis", "keys"].map(|key| item(row, key)).join(" ")).collect();
    println!("実際: 述語の一覧={out:?}");
    out
}

fn set(want: &[&str]) -> BTreeSet<String> {
    want.iter().map(|w| w.to_string()).collect()
}

#[test]
fn ac_0003_61_spec_table() {
    let flow = FLOW.replace("steps:\n  - { context: a, produces: E }\n  - { context: b, via: REL-0001 }\n", "").replace("FLOW-0001", "FLOW-0002");
    let o = see_spec(&[("spec/flows/FLOW-0002.yaml", &flow.replace("E2E-0001", "E2E-0002"))]);
    assert_ne!(o.output.stderr, "");
    let want = [
        "is_context component context context,layers,role,status",
        "is_context component context context,status",
        "depends_on relation context carries,from_context,pattern,relation,target,to_context",
        "translates translation value from,relation,source,to,value",
        "has_convention convention value unit",
        "is_aggregate component model context,root",
        "has_states state model -",
        "has_terminal_states state model -",
        "has_invariant contract model context,id,statement",
        "has_command capability model context,emits,name",
        "has_transition state model command,context,from,to",
        "is_event capability contract context,fields,published,version",
        "is_policy contract model after,before,context,id,name",
        "carries_through runtime flow steps,value",
        "promises contract flow id,tolerance",
        "accepts trace spec feature,requirement",
    ];
    assert_eq!(shapes(&o), set(&want));
    o.expect("is_context", "subject source", &[&format!("a {MAP_AT}:3"), &format!("b {MAP_AT}:6")]);
    for (predicate, line) in [("depends_on", 8), ("translates", 14)] {
        o.expect(predicate, "source", &[&format!("{MAP_AT}:{line}")]);
    }
    let lines = [("has_convention", 4), ("is_aggregate", 7), ("has_states", 7), ("has_terminal_states", 10), ("has_invariant", 12), ("has_transition", 14), ("is_policy", 24)];
    for (predicate, line) in lines {
        o.expect(predicate, "source", &[&format!("{MODEL_AT}:{line}")]);
    }
    let command = |name, emits, id| format!("{name} {emits} {id} {MODEL_AT}:7");
    let (go, nop) = (command("go", r#"["E"]"#, "F-96fede91506fdec3"), command("nop", "null", "F-187df3bda7e58efa"));
    o.expect("has_command", "name emits id source", &[&go, &nop]);
    o.expect("has_transition", "id", &["F-91bfacaceb247bae"]);
    o.expect("is_event", "subject fields source", &[&format!(r#"a.E ["id:string"] {MODEL_AT}:17"#), &format!("a.F [] {MODEL_AT}:21")]);
    o.has("is_event", "subject id", "a.F F-0ec8e480ca2f6295");
    let first = r#"FLOW-0001 [{"context":"a","via":""},{"context":"b","via":"REL-0001"}] spec/flows/FLOW-0001.yaml:2"#;
    o.expect("carries_through", "subject steps source", &[first, "FLOW-0002 [] spec/flows/FLOW-0002.yaml:2"]);
    o.expect("promises", "source", &["spec/flows/FLOW-0001.yaml:9", "spec/flows/FLOW-0002.yaml:6"]);
    o.expect("accepts", "source", &["spec/features/FEAT-0001.yaml:7"]);
}

#[test]
fn ac_0003_62_code_table() {
    let readers = ["go", "java", "netcobol", "rust", "cedar"].map(|lang| format!("lang: {lang}, by: telescope"));
    let w = project(
        &field(&readers.each_ref().map(String::as_str), A_AND_B),
        &[
            ("go.mod", "module x\n"),
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/lib.rs", ""),
            ("src/a/domain/x.go", "// 1\n// 2\npackage domain\n\nimport (\n\t\"fmt\"\n\t\"x/src/b/domain\"\n)\n\ntype T struct {\n\tN int\n}\n\nvar V domain.U\n"),
            ("src/b/domain/u.go", "package domain\n\ntype U int\n"),
            ("src/a/domain/x_test.go", "package domain\n\n// AC@0001-01\nfunc TestA() {}\n"),
            ("src/a/domain/J.java", "package p;\nimport q.K;\nclass J {\n  int n;\n}\n"),
            ("src/a/infra/K.java", "package q;\nclass K {}\n"),
            ("src/a/domain/P.cbl", "       PROGRAM-ID. P.\n           CALL 'Q'.\n           EXEC SQL DELETE FROM T END-EXEC.\n"),
            ("src/a/infra/Q.cbl", "       PROGRAM-ID. Q.\n"),
            ("src/a/domain/r.rs", "use crate::b::domain::s::S;\npub struct R {\n    pub n: S,\n}\nfn run() { std::process::Command::new(\"ls\"); }\n"),
            ("src/b/domain/s.rs", "pub struct S {}\n"),
            ("src/a/domain/c.cedarschema", "\nentity C;\n"),
        ],
    );
    let o = telescope(&w);
    let want = [
        "is_package component code context,lang,layer,name",
        "is_unit component code context,lang,layer,name",
        "declares_type component code context,layer,name",
        "declares_type component code context,lang,layer,name",
        "declares_program component code context,lang,layer,name",
        "declares_record component code count,lang,name",
        "declares_field component code name,type,wire",
        "depends_on relation dependency from_context,from_layer,target,to_context,to_layer",
        "depends_on relation dependency from_context,from_layer,target,to_context,to_layer,via",
        "depends_on relation dependency from_context,from_layer,program,target,to_context,to_layer,via",
        "imports_external relation dependency from_context,from_layer,target",
        "runs_process relation dependency from_context,from_layer,lang,target",
        "uses_type relation dependency from_context,from_layer,target,to_context,to_layer,type",
        "sql effect data op,table",
        "tested_by trace test file,lang,test",
    ];
    assert_eq!(shapes(&o), set(&want));
    o.expect("is_package", "subject source", &["src/a/domain src/a/domain/x.go:3", "src/b/domain src/b/domain/u.go:1"]);
    o.has("is_unit", "subject source", "src/a/domain/c.cedarschema src/a/domain/c.cedarschema:1");
    let (go, java, cobol, rust) = ("src/a/domain/x.go", "src/a/domain/J.java", "src/a/domain/P.cbl", "src/a/domain/r.rs");
    for (predicate, subject, at) in [
        ("declares_type", "src/a/domain.T", format!("{go}:10")),
        ("declares_type", "src/a/domain.J", format!("{java}:3")),
        ("declares_type", "src/a/domain/r.rs.R", format!("{rust}:2")),
        ("declares_type", "src/a/domain/c.cedarschema.C", "src/a/domain/c.cedarschema:2".into()),
        ("declares_program", "src/a/domain/P.cbl.P", format!("{cobol}:1")),
        ("declares_record", "src/a/domain.T", format!("{go}:10")),
        ("declares_field", "src/a/domain.T", format!("{go}:11")),
        ("declares_field", "src/a/domain.J", format!("{java}:4")),
        ("declares_field", "src/a/domain/r.rs.R", format!("{rust}:3")),
        ("depends_on", "src/a/domain", format!("{go}:7")),
        ("depends_on", "src/a/domain", format!("{java}:2")),
        ("depends_on", "src/a/domain/P.cbl", format!("{cobol}:2")),
        ("depends_on", "src/a/domain/r.rs", format!("{rust}:1")),
        ("imports_external", "src/a/domain", format!("{go}:6")),
        ("runs_process", "src/a/domain/r.rs", format!("{rust}:5")),
        ("uses_type", "src/a/domain", format!("{go}:14")),
        ("sql", "src/a/domain/P.cbl", format!("{cobol}:3")),
    ] {
        o.has(predicate, "subject source", &format!("{subject} {at}"));
    }
    o.expect("tested_by", "subject source", &["AC@0001-01 src/a/domain/x_test.go:4"]);
}
