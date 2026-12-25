//! FEAT-0008-IMPACT の受入テスト：影響範囲。
//! 結果と理由の文は値で調べ、引数の読み方・終了コード・標準エラーは、最後にまとめて実行ファイルで調べる。

use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::observation::domain::unobserved::Unobserved;
use sdh::specification::application::{bundles, load};
use sdh::specification::domain::bundle::{Bundle, Stage, bundle_names};
use sdh::verdict::application::impact::impact;
use sdh::verdict::application::judge::judge;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffMethod};
use sdh::verdict::domain::impact::Impact;
use sdh::verdict::domain::impact::origin::ImpactOrigin;
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::domain::report::Report;
use sdh::verdict::presentation::impact::{impact_json, impact_text};

use super::support::{Output, Workspace, enter};
use super::support::code_project::{FIELD_FILE, MAP_FILE, code_project, go, go_tests, visual_line};
use super::support::judging::{input_of, input_on_disk, listed};
use super::support::spec_project::{SpecProject, real_ids};

const ORDER: &str = "type Order struct{}\n";
const NON_CLAIMS: [&str; 3] = [
    "影響範囲は予測ではなく、今の仕様と観測事実の関連からたどった結果です",
    "たどれない部分に、影響が無いとは判定していません",
    "見直し始める工程と確認し直す工程成果物は、起点の要素がある場所だけから決めています（変更の内容は見ていません）",
];

/// 判定の入力と結果。工程成果物と、確認の方法（検査範囲と戦略設計は審査、ほかは承認）も入れる。
struct Judged(JudgeInput, Report);

impl Judged {
    fn new(mut input: JudgeInput, bundles: Vec<Bundle>) -> Judged {
        let kind = |stage| if matches!(stage, Stage::Field | Stage::Strategy) { SignoffKind::Examination } else { SignoffKind::Approval };
        input.signoff_methods = bundles.iter().map(|b| SignoffMethod { bundle: b.name.clone(), kind: kind(b.name.stage()) }).collect();
        input.bundles = bundles;
        let report = judge(&input);
        Judged(input, report)
    }

    /// 仕様だけの案件。
    fn of(project: &SpecProject) -> Judged {
        let input = input_of(project);
        let bundles = bundle_names(&input.spec).iter().map(|name| Bundle::collect(&input.spec, name, project.files()).unwrap()).collect();
        Judged::new(input, bundles)
    }

    /// フォルダーの案件。コードも観測する。
    fn on_disk(workspace: &Workspace) -> Judged {
        let loaded = load::load(workspace.path()).unwrap_or_else(|_| panic!("spec/ がありません"));
        let bundles = bundle_names(&loaded.spec).iter().map(|name| bundles::collect(&loaded, name).unwrap()).collect();
        Judged::new(input_on_disk(workspace.path()), bundles)
    }

    fn find(&self, origin: ImpactOrigin) -> Result<Impact, String> {
        let found = impact(&self.0, &self.1, origin);
        println!("実際: {origin:?} の影響範囲={found:#?}");
        found
    }

    fn from(&self, id: &str) -> Impact {
        self.find(ImpactOrigin::Element(id)).unwrap()
    }
}

/// 期待する一覧。`AC@` を ID の書き方に直し、文字の順に並べる。
fn sorted(items: &[&str]) -> Vec<String> {
    let mut items: Vec<String> = items.iter().map(|item| real_ids(item)).collect();
    items.sort();
    items
}

fn acceptance(impact: &Impact) -> Vec<&str> {
    impact.acceptance.iter().map(|id| id.as_str()).collect()
}

/// text の出力の、title で始まる節の行。字下げは除く。
fn section(text: &str, title: &str) -> Vec<String> {
    let lines = text.lines().skip_while(|line| !line.starts_with(title)).skip(1);
    lines.take_while(|line| line.starts_with("  ")).map(|line| line[2..].to_string()).collect()
}

/// 1 行の書き方の要求 1 つと、それを確かめる受入基準 1 つの機能仕様。
fn feature(number: &str, requirement: &str, touches: &str, acceptance: &str) -> String {
    format!(
        "format: sdh/feature@1\nid: FEAT-{number}\ntitle: t\nrequirements:\n  - {{ id: {requirement}, ears: e, rationale: r, touches: {{ {touches} }} }}\nacceptance:\n  - {{ id: {acceptance}, requirement: {requirement}, given: g, when: w, then: t }}\n"
    )
}

fn model(context: &str, rest: &str) -> String {
    format!("format: sdh/model@1\ncontext: {context}\n{rest}")
}

const A_ORDER: &str = "aggregates:\n  - { name: Order, root: Order, invariants: [{ id: INV-0001, statement: s, rationale: r }] }\n";

/// コンテキスト a と b の案件。a の集約 Order に FEAT-0001 が触れる。a から b への関係 REL-0001 がある。a と b にコードがある。
fn shop() -> SpecProject {
    let relation = "id: REL-0001, upstream: a, downstream: b, carries: [Order]";
    code_project("[builtin/*]", &["go"], &["name: a", "name: b"], &[relation])
        .with("spec/contexts/a/model.yaml", &model("a", A_ORDER))
        .with("spec/contexts/b/model.yaml", &model("b", "aggregates: []\n"))
        .with("spec/features/FEAT-0001.yaml", &feature("0001", "REQ-0001", "context: a, elements: [Order]", "AC@0001-01"))
        .with("src/a/domain/order.go", &go("domain", &[], ORDER))
        .with("src/b/domain/pay.go", &go("domain", &[], "type Pay struct{}\n"))
}

fn change(number: &str, affects: &str) -> String {
    format!("format: sdh/change@1\nid: CHG-{number}\ntitle: t\nsources: [OBS-0001]\nkind: modify\naffects: {affects}\nrationale: r\n")
}

const OBSERVATION: &str = "format: sdh/observation@1\nid: OBS-0001\ntitle: t\nsource: s\nnote: n\n";

fn example() -> Judged {
    Judged::on_disk(&Workspace::from_case("01-example-valid"))
}

#[test]
fn ac_0008_01_translation() {
    let found = example().from("TR-0002");
    let want = ["AC@0012-01", "E2E-0001", "FEAT-0012", "FLOW-0001", "REL-0002", "REQ-0012-01", "TR-0002", "コンテキスト settlement"];
    assert_eq!(found.spec, want.map(real_ids));
}

#[test]
fn ac_0008_02_element() {
    let judged = Judged::on_disk(&shop().on_disk());
    for (id, own) in [("INV-0001", vec!["INV-0001"]), ("Order", vec![]), ("a.Order", vec![])] {
        let found = judged.from(id);
        let want = [own, vec!["FEAT-0001", "REQ-0001", "AC@0001-01", "a.Order", "コンテキスト a"]].concat();
        assert_eq!(found.spec, sorted(&want), "{id}");
        assert_eq!(found.code, ["src/a/domain（コード解析）"], "{id}");
    }
}

#[test]
fn ac_0008_03_requirement() {
    let two = "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - { id: REQ-0001-01, ears: e, rationale: r, touches: { context: a } }\n  - { id: REQ-0001-02, ears: e, rationale: r }\nacceptance:\n  - { id: AC@0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }\n  - { id: AC@0001-02, requirement: REQ-0001-02, given: g, when: w, then: t }\n";
    let project = shop()
        .with("spec/features/FEAT-0001.yaml", two)
        .with("src/a/domain/one_test.go", &go_tests("domain", &["0001_01_One"]))
        .with("src/b/domain/two_test.go", &go_tests("domain", &["0001_02_Two"]));
    let judged = Judged::on_disk(&project.on_disk());
    let first = judged.from("REQ-0001-01");
    assert_eq!(first.spec, sorted(&["AC@0001-01", "REQ-0001-01", "コンテキスト a"]));
    assert_eq!((first.tests, first.code), (sorted(&["src/a/domain/one_test.go"]), sorted(&["src/a/domain（コード解析）"])));
    let second = judged.from("REQ-0001-02");
    assert_eq!(second.spec, sorted(&["AC@0001-02", "REQ-0001-02"]));
    assert_eq!((second.tests, second.code), (sorted(&["src/b/domain/two_test.go"]), vec![]));
}

fn quality(targets: &[(&str, &str)]) -> String {
    let targets: String = targets.iter().map(|(id, relates)| format!("  - {{ id: {id}, statement: t, relates_to: {relates} }}\n")).collect();
    format!("format: sdh/quality@1\ngoals:\n{targets}")
}

#[test]
fn ac_0008_04_context() {
    let project = shop().with("spec/strategic/quality.yaml", &quality(&[("QLT-0001", "[a]")]));
    let found = Judged::on_disk(&project.on_disk()).from("a");
    assert_eq!(found.spec, ["コンテキスト a"]);
    assert_eq!(found.code, ["src/a/domain（コード解析）"]);
    assert_eq!(found.monitoring, ["QLT-0001（品質の目標）"]);
}

#[test]
fn ac_0008_05_affects() {
    let project = shop()
        .with("spec/changes/CHG-0001.yaml", &change("0001", "[REL-0001, Order]"))
        .with("src/a/domain/one_test.go", &go_tests("domain", &["0001_01_One"]));
    let judged = Judged::on_disk(&project.on_disk());
    let (all, one, other) = (judged.from("CHG-0001"), judged.from("REL-0001"), judged.from("Order"));
    assert_eq!(all.origin, ["REL-0001", "Order"]);
    let union = |part: fn(&Impact) -> Vec<String>| {
        let mut items = [part(&one), part(&other)].concat();
        items.sort();
        items.dedup();
        items
    };
    let parts: [fn(&Impact) -> Vec<String>; 4] =
        [|i| i.spec.clone(), |i| i.code.clone(), |i| i.tests.clone(), |i| i.acceptance.iter().map(|id| id.to_string()).collect()];
    for part in parts {
        assert_eq!(part(&all), union(part));
    }
    assert!(!all.code.is_empty() && !all.tests.is_empty() && !all.acceptance.is_empty());
}

#[test]
fn ac_0008_06_loose() {
    let project = shop()
        .with("spec/laws.yaml", "format: sdh/laws@1\nlaws:\n  - { id: LAW-0001, statement: s, rationale: r }\n")
        .with("spec/changes/CHG-0002.yaml", &change("0002", "[LAW-0001]"));
    let found = Judged::of(&project).from("CHG-0002");
    assert_eq!(found.spec, [""; 0]);
    assert_eq!(found.untraceable, ["LAW-0001（関連をたどる規則が無い要素）"]);
    assert_eq!(found.reconfirmation.step.map(|step| step.number()), Some(3));
}

/// field.yaml の末尾に、使っている外部の公開契約を足す。
fn using(project: SpecProject, name: &str, contexts: &str) -> SpecProject {
    let field = String::from_utf8(project.files().0[FIELD_FILE].clone()).unwrap();
    project.with(FIELD_FILE, &format!("{field}external_contracts:\n  - {{ name: {name}, kind: api, provider: p, contexts: {contexts} }}\n"))
}

#[test]
fn ac_0008_07_dependents() {
    let project = using(shop(), "決済の API", "[b]")
        .with("spec/features/FEAT-0002.yaml", &feature("0002", "REQ-0002", "contracts: [決済の API]", "AC@0002-01"))
        .with("spec/features/FEAT-0003.yaml", &feature("0003", "REQ-0003", "contracts: [pub]", "AC@0003-01"))
        .with("spec/features/FEAT-0004.yaml", &feature("0004", "REQ-0004", "contracts: [ext]", "AC@0004-01"))
        .with("src/b/domain/pay_test.go", &go_tests("domain", &["0002_01_Pay"]))
        .with(
            MAP_FILE,
            "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n  - { name: b }\n  - { name: ext, external: { provider: p } }\nrelations:\n  - { id: REL-0002, upstream: ext, downstream: b, pattern: conformist, carries: [Order] }\npublic_contracts:\n  - { name: pub, kind: api, contexts: [a] }\n",
        );
    let judged = Judged::on_disk(&project.on_disk());
    let found = judged.from("決済の API");
    assert_eq!(found.spec, sorted(&["AC@0002-01", "FEAT-0002", "REQ-0002", "コンテキスト b", "公開契約 決済の API"]));
    assert_eq!((found.code, found.tests), (sorted(&["src/b/domain（コード解析）"]), sorted(&["src/b/domain/pay_test.go"])));
    assert_eq!(judged.from("pub").spec, sorted(&["AC@0003-01", "FEAT-0003", "REQ-0003", "コンテキスト a", "公開契約 pub"]));
    let external = judged.from("ext").spec;
    for wanted in sorted(&["AC@0004-01", "FEAT-0004", "REQ-0004", "コンテキスト b", "公開契約 ext"]) {
        assert!(external.contains(&wanted), "{wanted}");
    }
}

#[test]
fn ac_0008_08_same_name() {
    let found = Judged::of(&using(shop(), "Order", "[b]")).from("Order");
    for wanted in ["FEAT-0001", "a.Order", "コンテキスト a", "コンテキスト b", "公開契約 Order"] {
        assert!(found.spec.contains(&wanted.to_string()), "{wanted}");
    }
    assert_eq!(found.reconfirmation.step.map(|step| step.label()).as_deref(), Some("1 検査範囲を決める"));
}

#[test]
fn ac_0008_09_linked() {
    let test_x = go_tests("a", &["0001_01_X", "0001_01_Y", "0002_01_Z"]);
    let project = shop()
        .with("spec/features/FEAT-0001.yaml", &feature("0001", "REQ-0001", "context: a, elements: [Order]", "AC@0001-01-ONE"))
        .with("spec/features/FEAT-0002.yaml", &feature("0002", "REQ-0002", "context: b", "AC@0002-01"))
        .with("src/a/domain/order_test.go", &test_x);
    let found = Judged::on_disk(&project.on_disk()).from("Order");
    let id = real_ids("AC@0001-01-ONE");
    let file = "src/a/domain/order_test.go";
    let names = ["0001_01_X", "0001_01_Y"].map(|number| format!("{}_{number}", concat!("Test", "AC")));
    assert_eq!((acceptance(&found), found.tests.clone()), (vec![id.as_str()], vec![file.to_string()]));
    let retests: Vec<(&str, &str, &str)> = found.retests.iter().map(|r| (r.acceptance.as_str(), r.test.as_str(), r.file.as_str())).collect();
    assert_eq!(retests, [(id.as_str(), names[0].as_str(), file), (&id, &names[1], file)]);
    let text = impact_text(&found);
    assert_eq!(section(&text, "再実行するテスト"), names.map(|name| format!("{id}  {name}（{file}）")));
    assert!(!text.contains("0002_01_Z") && !impact_json(&found).contains("0002_01_Z"));
}

#[test]
fn ac_0008_10_no_test() {
    let text = impact_text(&example().from("TR-0002"));
    assert_eq!(section(&text, "再実行するテスト"), [real_ids("AC@0012-01  （結び付いたテストがありません）")]);
}

/// 目標のある案件。
fn monitored() -> Judged {
    let operations = "format: sdh/operations@1\nitems:\n  - { id: OPS-0001, title: t, relates_to: [Order] }\n  - { id: OPS-0002, title: t }\n";
    let project = shop().with("spec/strategic/quality.yaml", &quality(&[("QLT-0001", "[REQ-0001]"), ("QLT-0002", "[b]")])).with("spec/operations.yaml", operations);
    Judged::of(&project)
}

#[test]
fn ac_0008_11_reached() {
    assert_eq!(monitored().from("Order").monitoring, ["OPS-0001（運用の項目）", "QLT-0001（品質の目標）"]);
}

#[test]
fn ac_0008_12_origin() {
    let found = monitored().from("OPS-0002");
    assert_eq!((found.monitoring, found.spec), (vec!["OPS-0002（運用の項目）".to_string()], vec![]));
}

#[test]
fn ac_0008_13_parts() {
    let project = shop();
    let field = String::from_utf8(project.files().0[FIELD_FILE].clone()).unwrap();
    let project = project.with(FIELD_FILE, &format!("{field}out_of_field:\n  - {{ item: 外部, reason: r }}\n"));
    let mut judged = Judged::of(&project);
    judged.1.unobserved = vec![Unobserved::new("src/a/x.cob", "読めない"), Unobserved::new("zzz", "読めない")];
    let found = judged.from("Order");
    assert!(found.spec.contains(&"コンテキスト a".to_string()) && !found.spec.contains(&"コンテキスト b".to_string()));
    assert_eq!(found.untraceable, ["src/a/x.cob（読めない）", "外部（検査対象外）"]);
}

#[test]
fn ac_0008_14_non_claims() {
    let found = example().from("TR-0002");
    let text = impact_text(&found);
    let claims: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix("※ ")).collect();
    assert_eq!(claims, NON_CLAIMS);
    let json = json_read::parse(&impact_json(&found)).unwrap();
    assert_eq!(json.get("non_claims"), Some(&JsonValue::strs(&NON_CLAIMS)));
}

fn bundles_of(found: &Impact) -> Vec<(String, &'static str, &'static str)> {
    found.reconfirmation.bundles.iter().map(|b| (b.name.to_string(), b.kind.text(), b.reason.text())).collect()
}

const HAS_ORIGIN: &str = "起点の要素があるファイルを含む";
const AFTER_PREVIOUS: &str = "前の工程を確認し直すため";

/// フォルダーに書き出し、本番の入口で `sdh impact` を動かす。
fn entered(project: &SpecProject, args: &[&str]) -> Output {
    let w = project.on_disk();
    let output = enter(&[&["impact", "--root", w.path().to_str().unwrap()], args].concat(), "");
    println!("実際: impact {args:?} 終了コード={} 標準出力={} 標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

#[test]
fn ac_0008_15_earliest() {
    let project = shop().with("spec/changes/CHG-0001.yaml", &change("0001", "[REL-0001, Order]")).with("spec/observations/OBS-0001.yaml", OBSERVATION);
    let output = entered(&project, &["--format", "json", "CHG-0001"]);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    let json = json_read::parse(&output.stdout).unwrap();
    let rework = json.get("rework").unwrap();
    println!("実際: rework={rework:?}");
    let step = |number, title, bundle| JsonValue::object([("number", JsonValue::Int(number)), ("title", JsonValue::str(title)), ("bundle", JsonValue::str(bundle))]);
    assert_eq!(rework.get("step"), Some(&step(2, "戦略設計", "strategy")));
    let element = |name, step| JsonValue::object([("element", JsonValue::str(name)), ("step", step)]);
    let elements = vec![element("REL-0001", step(2, "戦略設計", "strategy")), element("Order", step(3, "戦術設計", "model"))];
    assert_eq!(rework.get("elements"), Some(&JsonValue::Array(elements)));
    let text = |item: &'_ JsonValue, key: &str| item.get(key).unwrap().as_str().unwrap().to_string();
    let kinds: Vec<(String, String)> = listed(rework, "bundles").iter().map(|b| (text(b, "bundle"), text(b, "kind"))).collect();
    let want = [("strategy", "審査"), ("model", "承認"), ("feature", "承認"), ("verify", "承認")];
    assert_eq!(kinds, want.map(|(name, kind)| (name.to_string(), kind.to_string())));
}

#[test]
fn ac_0008_16_feature_only() {
    let project = shop().with("spec/features/FEAT-0001.yaml", &feature("0001", "REQ-0001-01", "context: a", "AC@0001-01"));
    let found = Judged::of(&project).from("REQ-0001-01");
    assert!(impact_text(&found).contains("\n見直し始める工程：4 機能仕様（feature の成果物から見直す）"));
    let names: Vec<(String, &str)> = bundles_of(&found).into_iter().map(|(name, _, reason)| (name, reason)).collect();
    assert_eq!(names, [("feature".to_string(), HAS_ORIGIN), ("verify".to_string(), HAS_ORIGIN)]);
}

#[test]
fn ac_0008_17_chained() {
    // 流れに触れない機能仕様にすると、feature と verify には context-map.yaml が入らない
    let project = shop()
        .replacing(MAP_FILE, "pattern: customer-supplier", "pattern: customer-supplier, translations: [{ id: TR-0002, value: Order, source: s, from: {}, to: {}, rationale: r }]")
        .with("spec/changes/CHG-0001.yaml", &change("0001", "[TR-0002]"));
    let found = Judged::of(&project).from("TR-0002");
    let names: Vec<(String, &str)> = bundles_of(&found).into_iter().map(|(name, _, reason)| (name, reason)).collect();
    let want = [("strategy", HAS_ORIGIN), ("model", HAS_ORIGIN), ("feature", AFTER_PREVIOUS), ("verify", AFTER_PREVIOUS)];
    assert_eq!(names, want.map(|(name, reason)| (name.to_string(), reason)));
}

#[test]
fn ac_0008_18_undecided() {
    let project = shop().with("spec/changes/CHG-0001.yaml", &change("0001", "[OBS-0001]")).with("spec/observations/OBS-0001.yaml", OBSERVATION);
    let found = Judged::of(&project).from("CHG-0001");
    let text = impact_text(&found);
    println!("実際: 出力={text}");
    assert_eq!(section(&text, "見直し始める工程：決まらない（起点に、工程 1〜4 の成果物の要素が無い）"), ["OBS-0001：工程の成果物ではない"]);
    assert_eq!(section(&text, "確認し直す工程成果物"), ["（なし）"]);
    let json = json_read::parse(&impact_json(&found)).unwrap();
    assert_eq!(json.get("rework").unwrap().get("step"), Some(&JsonValue::Null));
}

/// 根拠のある案件。
fn with_bases() -> SpecProject {
    let basis = |kind: &str, reference: &str| format!("basis: [{{ kind: {kind}, ref: {reference} }}]");
    let translation = format!("translations: [{{ id: TR-0001, value: Order, source: s, from: {{}}, to: {{}}, rationale: r, {} }}]", basis("contract", "精算先との契約 第 5 条"));
    let elements = format!(
        "aggregates:\n  - {{ name: Order, root: Order, invariants: [{{ id: INV-0001, statement: s, rationale: r, {} }}] }}\npolicies:\n  - {{ id: POL-0001, name: Pol, statement: s, rationale: r, {} }}\n",
        basis("law", "消費税法 第 29 条"),
        basis("standard", "JIS X 0401")
    );
    let requirements = format!(
        "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - {{ id: REQ-0001-01, ears: e, rationale: r, {} }}\n  - {{ id: REQ-0001-02, ears: e, rationale: r }}\n",
        basis("law", "消費税法 第 30 条")
    );
    shop()
        .replacing(MAP_FILE, "pattern: customer-supplier", &format!("pattern: customer-supplier, {translation}"))
        .with("spec/contexts/a/model.yaml", &model("a", &elements))
        .with("spec/features/FEAT-0001.yaml", &requirements)
}

#[test]
fn ac_0008_19_match() {
    let judged = Judged::of(&with_bases());
    let from = |basis| judged.find(ImpactOrigin::Basis(basis)).unwrap();
    let tax = from("消費税法");
    let lines = ["INV-0001（law：消費税法 第 29 条）", "REQ-0001-01（law：消費税法 第 30 条）"];
    assert_eq!((&tax.origin[..], &tax.basis[..]), (&["INV-0001", "REQ-0001-01"].map(String::from)[..], &lines.map(String::from)[..]));
    assert!(!tax.spec.contains(&"REQ-0001-02".to_string()));
    let text = impact_text(&tax);
    assert!(text.starts_with(&format!("起点：INV-0001・REQ-0001-01\n一致した根拠：\n  {}\n  {}\n影響あり（仕様）：\n", lines[0], lines[1])));
    assert_eq!(from(" 精算先との契約 ").origin, ["TR-0001"]);
    assert_eq!(from("JIS X 0401").origin, ["POL-0001"]);
}

#[test]
fn ac_0008_20_by_id() {
    let found = Judged::of(&with_bases()).from("INV-0001");
    assert!(!impact_text(&found).contains("一致した根拠"));
    assert_eq!(json_read::parse(&impact_json(&found)).unwrap().get("basis"), Some(&JsonValue::Array(vec![])));
}

#[test]
fn ac_0008_21_no_match() {
    let with = |references: &[&str]| {
        let bases: Vec<String> = references.iter().map(|r| format!("{{ kind: law, ref: {r} }}")).collect();
        let policy = format!("policies:\n  - {{ id: POL-0001, name: Pol, statement: s, rationale: r, basis: [{}] }}\n", bases.join(", "));
        shop().with("spec/contexts/a/model.yaml", &model("a", &policy))
    };
    for (references, end) in [
        (&["消費税法 第 28 条"][..], "仕様に書かれている参照先：消費税法 第 28 条）"),
        (&[], "仕様に根拠（basis）が 1 つも書かれていません）"),
        (&["L2", "L1", "L1"], "仕様に書かれている参照先：L1・L2）"),
    ] {
        let output = entered(&with(references), &["--basis", "個人情報保護法"]);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert_eq!(output.stderr, format!("根拠 個人情報保護法 を参照先に含む要素が、仕様にありません（{end}\n"));
    }
}

/// コードも目標も無い起点の結果。
fn bare() -> Impact {
    Judged::of(&SpecProject::new().feature("FEAT-0001", "")).from("REQ-0001-01")
}

#[test]
fn ac_0008_24_text() {
    let text = impact_text(&bare());
    println!("実際: 出力={text}");
    let want = format!(
        "起点：REQ-0001-01\n影響あり（仕様）：\n  AC@0001-01\n  REQ-0001-01\n影響あり（コード）：\n  （なし）\n影響あり（テスト）：\n  （なし）\n再実行するテスト（影響ありの受入基準に結び付いたテスト）：\n  AC@0001-01  （結び付いたテストがありません）\n影響あり（監視）：\n  （なし）\nたどれない部分：\n  （なし）\n見直し始める工程：4 機能仕様（feature の成果物から見直す）。要素ごとの工程：\n  REQ-0001-01：4 機能仕様\n確認し直す工程成果物：\n  feature（承認。{HAS_ORIGIN}）\n  verify（承認。{HAS_ORIGIN}）\n{}",
        NON_CLAIMS.map(|claim| format!("※ {claim}\n")).concat()
    );
    assert_eq!(text, real_ids(&want));
}

#[test]
fn ac_0008_25_json() {
    let JsonValue::Object(items) = json_read::parse(&impact_json(&bare())).unwrap() else { panic!("オブジェクトではない") };
    let keys: Vec<&str> = items.iter().map(|(key, _)| key.as_str()).collect();
    println!("実際: 項目={items:?}");
    assert_eq!(keys, ["origin", "basis", "spec", "code", "tests", "acceptance", "retests", "monitoring", "untraceable", "rework", "non_claims"]);
    for key in ["basis", "code", "tests", "retests", "monitoring", "untraceable"] {
        assert_eq!(items.iter().find(|(k, _)| k == key).unwrap().1, JsonValue::Array(vec![]), "{key}");
    }
}

#[test]
fn ac_0008_27_code_label() {
    let source = "class X {}\n";
    let seen = visual_line("src/a/x.cs", "is_screen", r#"{"context":"a"}"#, "src/a/x.cs:1", source);
    let project = shop().with("src/a/x.cs", source).with(".sdh/visual/v.ndjson", &seen);
    let found = Judged::on_disk(&project.on_disk()).from("a");
    assert_eq!(found.code, ["src/a/domain（コード解析）", "src/a/x.cs（目視）"]);
}

#[test]
fn ac_0008_28_same_name() {
    let order = "aggregates:\n  - { name: Order, root: Order, invariants: [] }\n";
    let judged = Judged::of(&shop().with("spec/contexts/b/model.yaml", &model("b", order)).with("spec/features/FEAT-0001.yaml", &feature("0001", "REQ-0001", "context: a", "AC@0001-01")));
    assert_eq!(judged.from("Order").spec, sorted(&["a.Order", "b.Order", "コンテキスト a", "コンテキスト b"]));
    assert_eq!(judged.from("a.Order").spec, ["a.Order", "コンテキスト a"]);
}

/// 理由の文だけを調べる。終了コードと標準エラーは、下の sdh impact のテストで調べる。
#[test]
fn undecided_origins_have_a_reason() {
    let judged = Judged::of(&with_bases());
    let reason = |id| judged.find(ImpactOrigin::Element(id)).unwrap_err();
    assert_eq!(reason("NOPE"), "起点 NOPE が、仕様にも変更要求にもありません");
    assert_eq!(
        reason("Pol"),
        "起点 Pol は仕様にありますが、影響をたどる規則がありません（コンテキスト・集約・値オブジェクト・公開契約の名前か、関係・流れ・要求・機能などの ID で指定してください）"
    );
}

// ---- 実行ファイルで確かめる、引数・理由・終了コード

fn sdh_impact(w: &Workspace, args: &[&str]) -> Output {
    let output = w.sdh(&[&["impact"], args].concat());
    println!("実際: impact {args:?} 終了コード={}\n標準出力={}\n標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

#[test]
fn ac_0008_22_usage() {
    let w = with_bases().on_disk();
    for args in [&[][..], &["INV-0001", "POL-0001"], &["--basis", "消費税法", "INV-0001"], &["--basis", "  "]] {
        let output = sdh_impact(&w, args);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert!(output.stderr.contains("使い方: sdh impact <CHG または ID>") && output.stderr.contains("sdh impact --basis <根拠の参照先>"));
    }
    assert_eq!(sdh_impact(&w, &["--basis", "消費税法"]).code, 0);
}

#[test]
fn ac_0008_23_unknown() {
    let elements = "aggregates:\n  - { name: Order, root: Order, commands: [{ name: go }] }\nevents:\n  - { name: Done }\npolicies:\n  - { id: POL-0001, name: Pol, statement: s, rationale: r }\n";
    let laws = "format: sdh/laws@1\nlaws:\n  - { id: LAW-0001, title: t, rationale: r, forbid: { kind: relation, predicate: depends_on, subject: { context: a } } }\n";
    let w = shop().with("spec/contexts/a/model.yaml", &model("a", elements)).with("spec/laws.yaml", laws).on_disk();
    let refused = |id: &str| {
        let output = sdh_impact(&w, &[id]);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        output.stderr
    };
    assert!(refused("NOPE").starts_with("起点 NOPE が、仕様にも変更要求にもありません"));
    for id in ["LAW-0001", "Pol", "Done", "go"] {
        assert_eq!(
            refused(id),
            format!("起点 {id} は仕様にありますが、影響をたどる規則がありません（コンテキスト・集約・値オブジェクト・公開契約の名前か、関係・流れ・要求・機能などの ID で指定してください）\n")
        );
    }
}

#[test]
fn ac_0008_26_format() {
    let w = SpecProject::new().feature("FEAT-0001", "").on_disk();
    let run = |format: &str| sdh_impact(&w, &["--format", format, "REQ-0001-01"]);
    let text = run("text");
    assert!(text.code == 0 && text.stdout.starts_with("起点：REQ-0001-01\n"));
    assert_eq!(run("xml"), text);
    assert!(run("json").stdout.starts_with('{'));
}
