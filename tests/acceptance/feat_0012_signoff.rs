//! FEAT-0012-SIGNOFF の受入テスト。このファイルには工程成果物の名前と入るファイルを置き、ほかは下のモジュールに分ける。

mod confirm;
mod planned;
pub mod receipt;
mod record;
mod review;
mod sign;
pub mod solo;
mod undo;

use sdh::specification::domain::bundle::{Bundle, BundleName};

use super::support::confirming::{AUTHOR, Confirming, full_project};
use super::support::spec_project::SpecProject;

/// 工程成果物に入るファイル。
fn files(p: &SpecProject, name: &str) -> Vec<String> {
    let files = Bundle::collect(&p.spec(), &BundleName::parse(name).unwrap(), p.files()).unwrap().files;
    println!("実際: {name}={files:?}");
    files
}

#[test]
fn ac_0012_01_names() {
    let c = Confirming::new(&full_project());
    for (name, want) in [
        ("x", "工程成果物 \"x\" はありません（field・strategy・model・feature・verify・change:<ID>）"),
        ("change", "工程成果物 change には ID が要ります（例：change:CHG-0003）"),
        ("feature:FEAT-0001", "工程成果物 feature は、機能全部をまとめて確認します。ID は付けません（feature）"),
        ("field:x", "工程成果物 field に ID は付けません"),
    ] {
        let output = c.run(AUTHOR, &["examine", name], "");
        assert_eq!((output.code, output.stdout.as_str(), output.stderr), (2, "", format!("{want}\n")));
    }
}

/// コンテキスト main と shop、流れ 2 つ、機能仕様 2 つ、変更要求 1 つがある案件。
fn project() -> SpecProject {
    let map = "format: sdh/context-map@1\ncontexts:\n  - name: main\n  - name: shop\npublic_contracts:\n  - { name: 注文の API, kind: api, items: [{ name: a, description: d, data: d, change_risk: c }] }\n";
    let model = |context: &str, element: &str| format!("format: sdh/model@1\ncontext: {context}\nvalue_objects: [{{ name: {element} }}]\n");
    let flow = |id: &str| format!("format: sdh/flow@1\nid: {id}\ntitle: t\ncarries: Money\nsteps: [{{ context: main }}]\n");
    let p = SpecProject::new()
        .with("spec/strategic/context-map.yaml", map)
        .with("spec/strategic/glossary.yaml", "format: sdh/glossary@1\nterms: [{ term: t, meanings: [{ context: main, definition: d }] }]\n")
        .with("spec/flows/FLOW-0001.yaml", &flow("FLOW-0001"))
        .with("spec/flows/FLOW-0002.yaml", &flow("FLOW-0002"))
        .with("spec/contexts/main/model.yaml", &model("main", "Money"))
        .with("spec/contexts/shop/model.yaml", &model("shop", "Cart"))
        .with("spec/laws.yaml", "format: sdh/laws@1\nlaws:\n  - { id: LAW-0001, title: t, forbid: { kind: relation, subject: { context: main }, predicate: p, object: {} }, rationale: r }\n")
        .with("spec/polestars.yaml", "format: sdh/polestars@1\npolestars: [{ pattern: p, path: src/a.rs }]\n")
        .with("src/a.rs", "")
        .touching("{ context: main, flows: [FLOW-0001] }")
        .feature("FEAT-0002", "")
        .replacing("spec/features/FEAT-0002.yaml", "rationale: r", "rationale: r, touches: { elements: [Cart] }")
        .with(
            "spec/changes/CHG-0001.yaml",
            "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [x]\nkind: modify\naffects: [Cart, 注文の API]\nrationale: r\n",
        );
    p.expect(&[]);
    p
}

const STRATEGY: [&str; 4] = ["spec/flows/FLOW-0001.yaml", "spec/flows/FLOW-0002.yaml", "spec/strategic/context-map.yaml", "spec/strategic/glossary.yaml"];

#[test]
fn ac_0012_02_field_strategy_model() {
    let p = project();
    assert_eq!(files(&p, "field"), ["spec/field.yaml"]);
    assert_eq!(files(&p, "strategy"), STRATEGY);
    let own = ["spec/contexts/main/model.yaml", "spec/contexts/shop/model.yaml", "spec/laws.yaml", "spec/polestars.yaml", "spec/field.yaml"];
    let mut want = [&own[..], &STRATEGY].concat();
    want.sort();
    assert_eq!(files(&p, "model"), want);
}

#[test]
fn ac_0012_03_feature_and_verify() {
    let p = project();
    let want = [
        "spec/contexts/main/model.yaml",
        "spec/contexts/shop/model.yaml",
        "spec/features/FEAT-0001.yaml",
        "spec/features/FEAT-0002.yaml",
        "spec/flows/FLOW-0001.yaml",
    ];
    assert_eq!(files(&p, "feature"), want);
    assert_eq!(files(&p, "verify"), want);
}

#[test]
fn ac_0012_04_change() {
    let p = project();
    assert_eq!(files(&p, "change:CHG-0001"), ["spec/changes/CHG-0001.yaml", "spec/contexts/shop/model.yaml", "spec/strategic/context-map.yaml"]);
    let previous = BundleName::of_change("CHG-0001").previous();
    println!("実際: 前の工程={previous:?}");
    assert_eq!(previous, None);
}
