//! ID・名前の重なり・参照（SPEC-ID）と、選ぶ法則・sdh のバージョンの検査。

use super::*;

#[test]
fn ac_0001_27_valid_ids() {
    project()
        .feature("FEAT-0001", "")
        .feature("FEAT-0002-COUPON", "")
        .replacing("spec/features/FEAT-0002-COUPON.yaml", "AC@0002-01", "AC@0002-100-A1")
        .feature("FEAT-12345-SELF-UPDATE", "")
        .expect(&[]);
}

#[test]
fn ac_0001_28_invalid_child_ids() {
    const PATH: &str = "spec/features/FEAT-0003.yaml";
    let text = "format: sdh/feature@1\nid: FEAT-0003\ntitle: t\nrequirements:\n  - { id: REQ-3-01, ears: e, rationale: r }\n  - { id: AC@0003-02, ears: e, rationale: r }\n  - { id: REQ-0004-01, ears: e, rationale: r }\nacceptance:\n  - { id: AC@0003-03-low, requirement: REQ-3-01, given: g, when: w, then: t }\n";
    let form = |kind: &str| format!("の形が違います（{kind}-<機能仕様の番号>-<2 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）");
    project().with(PATH, text).expect(&[
        &format!("SPEC-ID {PATH}:5 ID \"REQ-3-01\" {}", form("REQ")),
        &format!("SPEC-ID {PATH}:6 ID \"AC@0003-02\" の種類が違います（ここでは REQ-）"),
        &format!("SPEC-ID {PATH}:7 ID \"REQ-0004-01\" の番号が、機能仕様 FEAT-0003 の番号と揃っていません"),
        &format!("SPEC-ID {PATH}:9 ID \"AC@0003-03-low\" {}", form("AC")),
    ]);
}

/// どの種類の要素も 1 つずつ持つ、誤りの無い案件。
fn every_kind() -> SpecProject {
    let map = "format: sdh/context-map@1\ncontexts:\n  - name: main\n  - name: shop\nrelations:\n  - id: REL-0001\n    upstream: main\n    downstream: shop\n    pattern: conformist\n    carries: [Money]\n    translations:\n      - { id: TR-0001, value: Money, source: raw, from: { a: b }, to: { a: c }, rationale: r }\n";
    project()
        .with(MAP, map)
        .with(MODEL, &(invariant("") + "value_objects: [{ name: Money }]\npolicies:\n  - { id: POL-0001, name: Rule, statement: s, rationale: r }\n"))
        .with(
            "spec/flows/FLOW-0001.yaml",
            &(flow("", "[{ context: main }, { context: shop, via: REL-0001 }]") + "end_to_end:\n  - { id: E2E-0001, statement: s, rationale: r }\n"),
        )
        .with("spec/laws.yaml", &law("relation", "{ context: main }", "{}"))
        .feature("FEAT-0002", "")
        .with("spec/changes/CHG-0001.yaml", &change("add", "[x]", "[main]", ""))
        .with("spec/observations/OBS-0001.yaml", &observation(""))
        .with("spec/decisions/ADR-0001.md", "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: t\n---\n")
        .with("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\nas: a\nwant: w\nso_that: s\n")
        .with("spec/strategic/quality.yaml", "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: s }\n")
        .with("spec/operations.yaml", "format: sdh/operations@1\nitems:\n  - { id: OPS-0001, statement: s }\n")
}

#[test]
fn ac_0001_29_kind_of_every_id() {
    every_kind().expect(&[]);
    for (path, kind) in [
        (MAP, "REL"),
        (MAP, "TR"),
        (MODEL, "INV"),
        (MODEL, "POL"),
        ("spec/flows/FLOW-0001.yaml", "FLOW"),
        ("spec/flows/FLOW-0001.yaml", "E2E"),
        ("spec/laws.yaml", "LAW"),
        ("spec/changes/CHG-0001.yaml", "CHG"),
        ("spec/observations/OBS-0001.yaml", "OBS"),
        ("spec/decisions/ADR-0001.md", "ADR"),
        ("spec/stories/STORY-0001.yaml", "STORY"),
        ("spec/strategic/quality.yaml", "QLT"),
        ("spec/operations.yaml", "OPS"),
    ] {
        let found = every_kind().replacing(path, &format!("id: {kind}-0001"), "id: XXX-0001").found();
        let want = format!(" ID \"XXX-0001\" の種類が違います（ここでは {kind}-）");
        assert_eq!(found.iter().filter(|line| line.starts_with("SPEC-ID ") && line.ends_with(&want)).count(), 1, "{kind}");
    }
}

#[test]
fn ac_0001_30_file_name() {
    for (path, kind) in [
        ("spec/features/FEAT-0002.yaml", "FEAT-0002"),
        ("spec/flows/FLOW-0001.yaml", "FLOW-0001"),
        ("spec/changes/CHG-0001.yaml", "CHG-0001"),
        ("spec/observations/OBS-0001.yaml", "OBS-0001"),
        ("spec/decisions/ADR-0001.md", "ADR-0001"),
        ("spec/stories/STORY-0001.yaml", "STORY-0001"),
    ] {
        let other = format!("{}3", &kind[..kind.len() - 1]);
        let found = every_kind().replacing(path, &format!("id: {kind}\n"), &format!("id: {other}\n")).found();
        let file = path.rsplit('/').next().unwrap();
        let want = format!(" ファイル名 \"{file}\" と ID \"{other}\" が揃っていません");
        assert_eq!(found.iter().filter(|line| line.starts_with("SPEC-ID ") && line.ends_with(&want)).count(), 1, "{path}");
    }
}

#[test]
fn ac_0001_31_same_id() {
    let map = "format: sdh/context-map@1\ncontexts:\n  - name: main\n  - name: shop\n\nrelations:\n  -\n    id: REL-0001\n    upstream: main\n    downstream: shop\n    pattern: conformist\n  - id: REL-0001\n    upstream: shop\n    downstream: main\n    pattern: conformist\n";
    project().with(MAP, map).expect(&[&format!("SPEC-ID {MAP}:12 ID \"REL-0001\" が重複しています（最初は {MAP}:8）")]);
}

#[test]
fn ac_0001_32_same_number() {
    let feature = "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - { id: REQ-0001-01, ears: e, rationale: r }\nacceptance:\n  - { id: AC@0001-01-ONE, requirement: REQ-0001-01, given: g, when: w, then: t }\n  - { id: AC@0001-01-TWO, requirement: REQ-0001-01, given: g, when: w, then: t }\n";
    let model = "format: sdh/model@1\ncontext: main\naggregates:\n  - name: Order\n    invariants:\n      - { id: INV-0001-ONE, statement: s, rationale: r }\n      - { id: INV-0001-TWO, statement: s, rationale: r }\n";
    project().with("spec/features/FEAT-0001.yaml", feature).with(MODEL, model).expect(&[
        "SPEC-ID spec/features/FEAT-0001.yaml:8 番号 AC@0001-01 を、キーワードを変えて 2 度使っています（AC@0001-01-ONE・AC@0001-01-TWO）",
        &format!("SPEC-ID {MODEL}:7 番号 INV-0001 を、キーワードを変えて 2 度使っています（INV-0001-ONE・INV-0001-TWO）"),
    ]);
}

/// 使っている外部の公開契約「決済の API」。name は 5 行目。
const USED_CONTRACT: &str =
    "external_contracts:\n  - name: 決済の API\n    kind: api\n    provider: A\n    items: [{ name: a, description: d }]\n";

/// 公開している契約。
pub fn public_contract(name: &str) -> String {
    format!("public_contracts:\n  - name: {name}\n    kind: api\n    items: [{{ name: a, description: d, data: d, change_risk: c }}]\n")
}

#[test]
fn ac_0001_33_same_name() {
    let field = FIELD.replace("main", "ordering") + USED_CONTRACT;
    let map = "format: sdh/context-map@1\ncontexts:\n  - name: ordering\n  - name: ordering\n  - name: payment\n".to_string() + &public_contract("決済の API");
    project()
        .with("spec/field.yaml", &field)
        .with(MAP, &map)
        .with("spec/contexts/ordering/model.yaml", "format: sdh/model@1\ncontext: ordering\nvalue_objects: [{ name: Money }, { name: Money }]\n")
        .with("spec/contexts/payment/model.yaml", "format: sdh/model@1\ncontext: payment\nvalue_objects: [{ name: Money }]\n")
        .expect(&[
            &format!("SPEC-ID {MAP}:4 コンテキスト \"ordering\" が重複しています"),
            "SPEC-ID spec/contexts/ordering/model.yaml 値オブジェクト \"Money\" が重複しています",
            "SPEC-ID spec/field.yaml:5 公開契約 \"決済の API\" が重複しています（external_contracts・external・public_contracts を通して、違う名前にします）",
        ]);
}

#[test]
fn ac_0001_34_number_and_keyword() {
    for (id, number, word) in [
        ("FEAT-0009-DOOD", "FEAT-0009", "DOOD"),
        ("AC@0009-01-SOCKET-GID", "AC@0009-01", "SOCKET-GID"),
        ("REQ-0001-05", "REQ-0001-05", ""),
        ("ADR-0001", "ADR-0001", ""),
    ] {
        let id = real_ids(id);
        println!("実際: {id}={}・{}", number_part(&id), keyword(&id));
        assert_eq!((number_part(&id), keyword(&id)), (real_ids(number).as_str(), word));
    }
    let id = AcceptanceId::new(&real_ids("AC@0009-01-SOCKET-GID"));
    assert_eq!((id.number(), id.keyword()), (real_ids("AC@0009-01").as_str(), "SOCKET-GID"));
    assert!(id.same_number(&AcceptanceId::new(&real_ids("AC@0009-01"))));
    assert_ne!(id, AcceptanceId::new(id.number()));
}

#[test]
fn ac_0001_35_touches() {
    const AT: &str = "SPEC-ID spec/features/FEAT-0001.yaml:5";
    project().touching("{ context: shipping, flows: [FLOW-0009], elements: [Shipment], contracts: [決済] }").expect(&[
        &format!("{AT} コンテキスト \"shipping\" は context-map.yaml にありません"),
        &format!("{AT} 流れ \"FLOW-0009\" はありません"),
        &format!("{AT} 要素 \"Shipment\" は仕様にありません"),
        &format!("{AT} 公開契約 \"決済\" はありません（field.yaml の external_contracts か、context-map.yaml の external・public_contracts に書いた名前を書きます）"),
    ]);
}

#[test]
fn ac_0001_36_names_of_elements() {
    let model = "format: sdh/model@1\ncontext: lending\nvalue_objects: [{ name: LoanId }]\naggregates:\n  - name: Loan\n    invariants: [{ id: INV-0001, statement: s, rationale: r }]\n    commands: [{ name: lend }]\nevents: [{ name: Lent }]\npolicies: [{ id: POL-0001, name: Rule, statement: s, rationale: r }]\n";
    let with = |elements: &str| {
        project()
            .with("spec/field.yaml", &FIELD.replace("main", "lending"))
            .with(MAP, &CONTEXT_MAP.replace("main", "lending"))
            .with("spec/contexts/lending/model.yaml", model)
            .touching(&format!("{{ elements: [{elements}] }}"))
    };
    with("Loan, LoanId, lending.LoanId, lending.Loan, lending.Lent, Rule, Lent, lend, lending, INV-0001").expect(&[]);
    for unknown in ["loan", "lending.lend", "lending.POL-0001", "lending.Rule"] {
        with(unknown).expect(&[&format!("SPEC-ID spec/features/FEAT-0001.yaml:5 要素 \"{unknown}\" は仕様にありません")]);
    }
}

#[test]
fn ac_0001_37_references_of_a_change() {
    project()
        .with("spec/changes/CHG-0001.yaml", &change("add", "[OBS-0009, issue-1]", "[Nope]", "story: STORY-0009\n"))
        .feature("FEAT-0002", "stories: [STORY-0009]\n")
        .expect(&[
            "SPEC-ID spec/changes/CHG-0001.yaml:2 観測記録 \"OBS-0009\" はありません",
            "SPEC-ID spec/changes/CHG-0001.yaml:2 要素 \"Nope\" は仕様にありません",
            "SPEC-ID spec/changes/CHG-0001.yaml:2 ストーリー \"STORY-0009\" はありません",
            "SPEC-ID spec/features/FEAT-0002.yaml:2 ストーリー \"STORY-0009\" はありません",
        ]);
}

#[test]
fn ac_0001_38_references_of_the_map() {
    let map = "format: sdh/context-map@1\ncontexts:\n  - { name: main, layers: [domain] }\n  - name: shop\nrelations:\n  - id: REL-0001\n    upstream: main\n    downstream: shop\n    pattern: conformist\n    carries: [Yen]\n    translations:\n      - { id: TR-0001, value: Money, source: raw, from: { a: b }, to: { a: c }, rationale: r }\n";
    let p = with_code("  contexts:\n    - { match: \"a/**\", context: main, layer: app }\n    - { match: \"b/**\", context: shop, layer: app }\n")
        .with(MAP, map)
        .with("spec/polestars.yaml", "format: sdh/polestars@1\npolestars:\n  - { pattern: p, path: src/good.rs }\n  - { pattern: p, path: src/none.rs }\n")
        .with("src/good.rs", "");
    let without_model = [
        "SPEC-ID spec/field.yaml 層 \"app\" は、コンテキスト \"main\" の layers にありません".to_string(),
        "SPEC-ID spec/polestars.yaml 手本コードのファイル \"src/none.rs\" がありません".into(),
        format!("SPEC-ID {MAP}:12 変換の値 \"Money\" は、関係 REL-0001 の carries にありません"),
    ];
    let mut want: Vec<&str> = without_model.iter().map(String::as_str).collect();
    p.expect(&want);
    let carries = format!("SPEC-ID {MAP}:6 値オブジェクト \"Yen\" は、どのモデルにもありません");
    want.push(&carries);
    p.with(MODEL, "format: sdh/model@1\ncontext: main\n").expect(&want);
}

#[test]
fn ac_0001_39_relates_to() {
    project()
        .with(MAP, &format!("{CONTEXT_MAP}  - name: ordering\n"))
        .with("spec/decisions/ADR-0001.md", "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: t\nrelates_to: [CONTEXT-BOUNDARY, ordering, NO-SUCH-THING]\n---\n")
        .with("spec/observations/OBS-0001.yaml", &observation("measurements: [{ target: QLT-0099, value: 1 }]\n"))
        .expect(&[
            "SPEC-ID spec/decisions/ADR-0001.md:3 関わるもの \"NO-SUCH-THING\" は、法則にも仕様の要素にもありません",
            "SPEC-ID spec/observations/OBS-0001.yaml:2 目標 \"QLT-0099\" は quality.yaml・operations.yaml にありません",
        ]);
}

#[test]
fn ac_0001_40_via_of_flow_steps() {
    const AT: &str = "spec/flows/FLOW-0001.yaml";
    project()
        .with(AT, &flow("", "[{ context: main, via: REL-0001 }, { context: main }, { context: main, via: REL-0009 }]"))
        .expect(&[
            &format!("SPEC-ID {AT} 流れの最初のステップに via は書けません"),
            &format!("SPEC-SCHEMA {AT} 流れの 2 番目のステップ（main）に via がありません"),
            &format!("SPEC-ID {AT} 関係 \"REL-0009\" は context-map.yaml にありません"),
        ]);
}

#[test]
fn ac_0001_41_direction_of_a_relation() {
    let map = "format: sdh/context-map@1\ncontexts: [{ name: main }, { name: ordering }, { name: payment }]\nrelations:\n  - { id: REL-0001, upstream: ordering, downstream: payment, pattern: conformist }\n";
    project()
        .with(MAP, map)
        .with("spec/flows/FLOW-0001.yaml", &flow("", "[{ context: payment }, { context: ordering, via: REL-0001 }]"))
        .expect(&["SPEC-ID spec/flows/FLOW-0001.yaml 関係 REL-0001 は payment → ordering を結んでいません（ordering → payment です）"]);
}

pub fn with_laws(laws: &str) -> SpecProject {
    project().with("spec/field.yaml", &format!("format: sdh/field@1\ncontexts: [main]\nlaws: [{laws}]\n"))
}

#[test]
fn ac_0001_42_laws_that_match() {
    let p = with_laws("\"builtin/SPEC-*\", SPEC-ID, \"SPEC-??\", \"project/*\"");
    p.expect(&[]);
    let selected = p.spec().selected_laws();
    println!("実際: 選んだ法則={selected:?}");
    let want = ["SPEC-BLUR", "SPEC-ID", "SPEC-LIVE-CHANGE", "SPEC-RATIONALE", "SPEC-SCHEMA"];
    assert_eq!(selected.iter().map(String::as_str).collect::<Vec<_>>(), want);
}

pub fn no_law(pattern: &str) -> String {
    format!(
        "SPEC-ID spec/field.yaml laws の \"{pattern}\" に当たる法則がありません。組み込みの法則は builtin/<ID>、案件の法則（spec/laws.yaml）は project/<ID> で書きます（ID のキーワードも省かない。* も使えます）"
    )
}

#[test]
fn ac_0001_43_laws_that_do_not_match() {
    with_laws("builtin/AC-TETS, \"NOPE-*\", project/LAW-0001").expect(&[&no_law("builtin/AC-TETS"), &no_law("NOPE-*"), &no_law("project/LAW-0001")]);
    let direct = law("relation", "{ context: main }", "{}").replace("LAW-0001", "LAW-0001-DIRECT");
    with_laws("project/LAW-0001").with("spec/laws.yaml", &direct).expect(&[&no_law("project/LAW-0001")]);
    with_laws("\"project/LAW-0001-*\"").with("spec/laws.yaml", &direct).expect(&[]);
}

pub fn with_min_version(value: &str) -> SpecProject {
    project().with("spec/harness.yaml", &format!("format: sdh/harness@1\n{value}"))
}

#[test]
fn ac_0001_44_version_boundary() {
    for (version, is_old) in [("0.9.18", false), ("0.9.19", false), ("v0.9.19", false), ("0.9.20", true), ("0.10.0", true)] {
        let message = format!("SPEC-SCHEMA spec/harness.yaml sdh コマンドの版 0.9.19 は、min_tool_version {version} より古いので使えません");
        let want = [message.as_str()];
        with_min_version(&format!("min_tool_version: {version}\n")).expect(if is_old { &want } else { &[] });
    }
}

#[test]
fn ac_0001_45_version_form() {
    for (line, bad) in [("min_tool_version: 1.0\n", "1.0"), ("min_tool_version: abc\n", "abc"), ("min_tool_version: \"\"\n", ""), ("", "")] {
        let message = format!("SPEC-SCHEMA spec/harness.yaml min_tool_version \"{bad}\" の形が違います（例：0.1.0）");
        let want = [message.as_str()];
        with_min_version(line).expect(if bad.is_empty() { &[] } else { &want });
    }
}

#[test]
fn ac_0001_46_requirement_of_another_feature() {
    project().feature("FEAT-0012", "").feature("FEAT-0013", "").replacing("spec/features/FEAT-0013.yaml", "requirement: REQ-0013-01", "requirement: REQ-0012-01").expect(&[
        "SPEC-ID spec/features/FEAT-0013.yaml:7 要求 \"REQ-0012-01\" は、この機能仕様にありません",
    ]);
}

#[test]
fn ac_0001_47_folder_of_a_model() {
    const PATH: &str = "spec/contexts/payment/model.yaml";
    for (context, known) in [("settlement", true), ("nowhere", false)] {
        let folder = format!("SPEC-ID {PATH} context \"{context}\" が、置き場所のフォルダー名 \"payment\" と違います");
        let missing = format!("SPEC-ID {PATH} コンテキスト \"{context}\" は context-map.yaml にありません");
        let want = [folder.as_str(), missing.as_str()];
        project()
            .with(MAP, &format!("{CONTEXT_MAP}  - name: payment\n  - name: settlement\n"))
            .with(PATH, &format!("format: sdh/model@1\ncontext: {context}\n"))
            .expect(if known { &want[..1] } else { &want });
    }
}

#[test]
fn ac_0001_48_unknown_contexts() {
    let field = "format: sdh/field@1\ncontexts: [main, c1]\ncode:\n  contexts: [{ match: \"a/**\", context: c2, layer: x }]\n".to_string()
        + &USED_CONTRACT.replace("    kind", "    contexts: [c7]\n    kind");
    let map = format!(
        "{CONTEXT_MAP}relations:\n  - {{ id: REL-0001, upstream: c4, downstream: main, pattern: conformist }}\n  - {{ id: REL-0002, upstream: main, downstream: c5, pattern: conformist }}\n{}",
        public_contract("貸出の API").replace("    kind", "    contexts: [c8]\n    kind")
    );
    let want: Vec<String> = [
        ("c1", "spec/field.yaml"),
        ("c2", "spec/field.yaml"),
        ("c3", "spec/strategic/glossary.yaml"),
        ("c4", "spec/strategic/context-map.yaml:5"),
        ("c5", "spec/strategic/context-map.yaml:6"),
        ("c6", "spec/flows/FLOW-0001.yaml"),
        ("c7", "spec/field.yaml:6"),
        ("c8", "spec/strategic/context-map.yaml:8"),
        ("c9", "spec/laws.yaml:3"),
        ("c10", "spec/laws.yaml:3"),
    ]
    .map(|(name, at)| format!("SPEC-ID {at} コンテキスト \"{name}\" は context-map.yaml にありません"))
    .to_vec();
    project()
        .with("spec/field.yaml", &field)
        .with(MAP, &map)
        .with("spec/strategic/glossary.yaml", "format: sdh/glossary@1\nterms: [{ term: t, meanings: [{ context: c3, definition: d }] }]\n")
        .with("spec/flows/FLOW-0001.yaml", &flow("", "[{ context: c6 }]"))
        .with("spec/laws.yaml", &law("relation", "{ context: c9 }", "{ context: c10 }"))
        .expect(&want.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn ac_0001_49_unknown_elements() {
    project()
        .with(MODEL, "format: sdh/model@1\ncontext: main\n")
        .with("spec/flows/FLOW-0001.yaml", &flow("", "[{ context: main }]").replace("Money", "Yen"))
        .with("spec/observations/OBS-0001.yaml", &observation("relates_to: [Nope]\n"))
        .with("spec/strategic/quality.yaml", "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: s, relates_to: [Nope] }\n")
        .with("spec/operations.yaml", "format: sdh/operations@1\nitems:\n  - { id: OPS-0001, statement: s, relates_to: [Nope] }\n")
        .expect(&[
            "SPEC-ID spec/flows/FLOW-0001.yaml:2 値オブジェクト \"Yen\" は、どのモデルにもありません",
            "SPEC-ID spec/observations/OBS-0001.yaml:2 要素 \"Nope\" は仕様にありません",
            "SPEC-ID spec/strategic/quality.yaml:3 要素 \"Nope\" は仕様にありません",
            "SPEC-ID spec/operations.yaml:3 要素 \"Nope\" は仕様にありません",
        ]);
}

#[test]
fn ac_0001_50_struct_types() {
    let found = with_code("  readers:\n    - &r { lang: go, by: telescope }\n    - *r\n")
        .replacing("spec/field.yaml", "code:", "search: [1]\ncode:")
        .touching("7")
        .found();
    for want in [
        "SPEC-SCHEMA spec/features/FEAT-0001.yaml:8 値の型が違います：line 8: cannot unmarshal !!str into spec.Touches",
        "SPEC-SCHEMA spec/field.yaml:4 値の型が違います：line 4: cannot unmarshal !!seq into spec.FlowSearch",
        "SPEC-SCHEMA spec/field.yaml:8 値の型が違います：line 8: cannot unmarshal !!alias into spec.Reader",
    ] {
        assert!(found.iter().any(|line| line == want), "{want}");
    }
}

#[test]
fn ac_0001_51_unreadable_files() {
    let w = project().feature("FEAT-0002", "").replacing("spec/features/FEAT-0002.yaml", "title: t\n", "").on_disk();
    for path in ["spec/features/FEAT-0020.yaml", "spec/laws.yaml", "spec/decisions/ADR-0009.md"] {
        std::fs::create_dir_all(w.join(path)).unwrap();
    }
    let found = lines(&load(w.path()).unwrap().all_problems("0.9.19"));
    println!("実際: 指摘={found:?}");
    assert_eq!(found.len(), 3);
    assert!(found[0].starts_with("SPEC-SCHEMA spec/laws.yaml 読めません："));
    assert_eq!(found[1], "SPEC-SCHEMA spec/features/FEAT-0002.yaml:1 ファイルの先頭：必須の項目 \"title\" がありません");
    assert!(found[2].starts_with("SPEC-SCHEMA spec/features/FEAT-0020.yaml 読めません："));
}

#[test]
fn ac_0001_53_contracts_in_affects() {
    project()
        .with("spec/field.yaml", &(FIELD.to_string() + USED_CONTRACT))
        .with(MAP, &(CONTEXT_MAP.to_string() + &public_contract("貸出の API")))
        .with("spec/changes/CHG-0001.yaml", &change("add", "[x]", "[決済の API, 貸出の API]", ""))
        .touching("{ elements: [決済の API] }")
        .with("spec/observations/OBS-0001.yaml", &observation("relates_to: [決済の API]\n"))
        .with("spec/strategic/quality.yaml", "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: s, relates_to: [決済の API] }\n")
        .with("spec/decisions/ADR-0001.md", "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: t\nrelates_to: [決済の API]\n---\n")
        .expect(&[
            "SPEC-ID spec/features/FEAT-0001.yaml:5 要素 \"決済の API\" は仕様にありません",
            "SPEC-ID spec/observations/OBS-0001.yaml:2 要素 \"決済の API\" は仕様にありません",
            "SPEC-ID spec/strategic/quality.yaml:3 要素 \"決済の API\" は仕様にありません",
            "SPEC-ID spec/decisions/ADR-0001.md:3 関わるもの \"決済の API\" は、法則にも仕様の要素にもありません",
        ]);
}

#[test]
fn ac_0001_54_time_numbers() {
    let model = "format: sdh/model@1\ncontext: main\naggregates:\n  - name: Order\n    invariants:\n      - { id: INV-0X54G1A8-KEEP, statement: s, rationale: r }\n";
    let contract = "environment_contracts:\n  - { id: ENV-0X54G1A8, statement: s, used_in: [build], environments: [linux], breaks: b, verify: { by: test } }\n";
    project()
        .with("spec/field.yaml", &(FIELD.to_string() + contract))
        .with(MODEL, model)
        .feature("FEAT-0X54G1A8-COUPON", "")
        .replacing("spec/features/FEAT-0X54G1A8-COUPON.yaml", "AC@0X54G1A8-01", "AC@0X54G1A8-01-USE")
        .feature("FEAT-00000000", "")
        .feature("FEAT-0001-OLD", "")
        .expect(&[]);
    for (id, want) in [
        ("FEAT-0X54G1A8-COUPON", "FEAT-0X54G1A8"),
        ("REQ-0X54G1A8-01-USE", "REQ-0X54G1A8-01"),
        ("AC@0X54G1A8-01-USE", "AC@0X54G1A8-01"),
        ("INV-0X54G1A8-KEEP", "INV-0X54G1A8"),
        ("ENV-0X54G1A8", "ENV-0X54G1A8"),
    ] {
        let id = real_ids(id);
        println!("実際: {id}={}", number_part(&id));
        assert_eq!(number_part(&id), real_ids(want));
    }
}

#[test]
fn ac_0001_55_wrong_time_numbers() {
    let ids = ["POL-0X54G1A", "POL-0X54G1A8B", "POL-0x54g1a8", "POL-0X54G1AI", "POL-AX54G1A8", "POL-0001READ", "POL-001"];
    let policies: String = ids.iter().enumerate().map(|(i, id)| format!("  - {{ id: {id}, name: P{i}, statement: s, rationale: r }}\n")).collect();
    let form = "の形が違います（POL-<番号>。番号は、sdh new が付ける 8 文字か、4 桁以上の数字。後ろに -<英大文字のキーワード> を付けてよい）";
    let want: Vec<String> = ids.iter().enumerate().map(|(i, id)| format!("SPEC-ID {MODEL}:{} ID \"{id}\" {form}", i + 4)).collect();
    let want: Vec<&str> = want.iter().map(String::as_str).collect();
    project().with(MODEL, &format!("format: sdh/model@1\ncontext: main\npolicies:\n{policies}")).expect(&want);
}

#[test]
fn ac_0001_56_children_of_a_time_number() {
    const PATH: &str = "spec/features/FEAT-0X54G1A8.yaml";
    let text = "format: sdh/feature@1\nid: FEAT-0X54G1A8\ntitle: t\nrequirements:\n  - { id: REQ-0X54G1A9-01, ears: e, rationale: r }\nacceptance:\n  - { id: AC@0X54G1A8-1, requirement: REQ-0X54G1A9-01, given: g, when: w, then: t }\n";
    project().with(PATH, text).expect(&[
        &format!("SPEC-ID {PATH}:5 ID \"REQ-0X54G1A9-01\" の番号が、機能仕様 FEAT-0X54G1A8 の番号と揃っていません"),
        &format!("SPEC-ID {PATH}:7 ID \"AC@0X54G1A8-1\" の形が違います（AC-<機能仕様の番号>-<2 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）"),
    ]);
}

#[test]
fn ac_0001_57_same_time_number() {
    let model = "format: sdh/model@1\ncontext: main\npolicies:\n  - { id: POL-0X54G1A8-ONE, name: A, statement: s, rationale: r }\n  - { id: POL-0X54G1A8-TWO, name: B, statement: s, rationale: r }\n";
    let want = format!("SPEC-ID {MODEL}:5 番号 POL-0X54G1A8 を、キーワードを変えて 2 度使っています（POL-0X54G1A8-ONE・POL-0X54G1A8-TWO）");
    project().with(MODEL, model).expect(&[&want]);
}
