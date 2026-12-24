//! 約束に入るもの：所属・依存・法則・モデル・流れ・要求・手本・設計判断。

use super::{EXAMPLE, ORDER, has, has_not, run, text};
use crate::support::Workspace;
use crate::support::spec_project::SpecProject;

const LAYERS: &str = "layers: [domain, application, infrastructure]";
pub const DOMAIN: &str = "src/a/domain/x.go";
pub const APPLICATION: &str = "src/a/application/x.go";

/// コンテキスト a・b・b2 がある案件。コードは src/<コンテキスト>/<層>/ に置く。
pub fn project(relations: &str) -> SpecProject {
    let place = |context: &str| ["domain", "application", "infrastructure"].map(|l| format!("    - {{ match: \"src/{context}/{l}/**\", context: {context}, layer: {l} }}\n")).concat();
    let field = format!("format: sdh/field@1\ncontexts: [a, b, b2]\ncode:\n  include: [src/**]\n  contexts:\n{}{}{}", place("a"), place("b"), place("b2"));
    let map = format!(
        "format: sdh/context-map@1\ncontexts:\n  - {{ name: a, title: 注文, role: orbital, {LAYERS} }}\n  - {{ name: b, {LAYERS} }}\n  - {{ name: b2, {LAYERS} }}\nrelations:\n{relations}"
    );
    SpecProject::new().with("spec/field.yaml", &field).with("spec/strategic/context-map.yaml", &map)
}

/// code の内容だけを決めた、小さい案件。
fn with_code(code: &str) -> Workspace {
    SpecProject::new().with("spec/field.yaml", &format!("format: sdh/field@1\ncontexts: [main]\ncode:\n{code}")).on_disk()
}

#[test]
fn ac_0018_01_example() {
    let output = run(&Workspace::from_case(EXAMPLE), &[ORDER]);
    assert_eq!(output.stdout.lines().next(), Some("src/ordering/domain/order.go：コンテキスト ordering・層 domain・役割 stellar-core"));
    assert_eq!(output.code, 0);
}

#[test]
fn ac_0018_02_first_match() {
    let w = with_code(
        "  include: [src/**]\n  contexts:\n    - { match: src/a/**, context: main, layer: domain }\n    - { match: src/a/db/**, context: main, layer: infrastructure }\n",
    );
    has(&text(&w, "src/a/db/x.go"), &["src/a/db/x.go：コンテキスト main・層 domain\n"]);
}

#[test]
fn ac_0018_03_no_match() {
    let w = with_code("  include: [src/**]\n  contexts:\n    - { match: src/a/**, context: main, layer: domain }\n");
    let output = run(&w, &["src/b/y.go", "README.md"]);
    let lines: Vec<&str> = output.stdout.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.len(), 2);
    has(lines[0], &["src/b/y.go：", "検査範囲のコードですが、field.yaml の code.contexts のどれにも当てはまりません"]);
    has(lines[1], &["README.md：", "検査範囲（field.yaml の code）の外です。sdh の法則では判定されません"]);
    assert_eq!(output.code, 0);
}

#[test]
fn ac_0018_04_excluded() {
    let w = with_code("  include: [src/**]\n  exclude: [src/a/gen/**]\n  contexts:\n    - { match: src/a/**, context: main, layer: domain }\n");
    let shown = text(&w, "src/a/gen/x.go");
    has(&shown, &["：コンテキスト main・層 domain\n", "依存してよい先："]);
    has(shown.lines().nth(1).unwrap(), &["検査範囲の include・exclude の外なので、sdh check はこのファイルを読みません"]);
}

#[test]
fn ac_0018_05_no_upstream() {
    let shown = text(&Workspace::from_case(EXAMPLE), ORDER);
    has(&shown, &["ほかのコンテキストへの依存は、関係が宣言されていないので不可 [CONTEXT-BOUNDARY]", "payment（REL-0001、customer-supplier）。下流には依存しない"]);
}

#[test]
fn ac_0018_06_upstream() {
    let relations = "  - { id: REL-0001, upstream: b, downstream: a, pattern: customer-supplier, carries: [Money] }\n  - { id: REL-0002, upstream: b2, downstream: a, pattern: conformist, status: deprecated }\n";
    let shown = text(&project(relations).on_disk(), DOMAIN);
    has(&shown, &["上流のコンテキスト：b（REL-0001、customer-supplier。運ぶ値 Money）", "[CONTEXT-BOUNDARY]", "[CARRIES-TYPE]"]);
    has_not(&shown, &["b2", "REL-0002"]);
}

#[test]
fn ac_0018_07_layer() {
    let w = project("").on_disk();
    let rule = |file| text(&w, file).lines().find(|l| l.ends_with("[LAYER-DIRECTION]")).unwrap().to_string();
    has(&rule(DOMAIN), &["application・infrastructure に依存しない"]);
    has(&rule(APPLICATION), &["application 層のコードに、ドメイン層から依存させない"]);
}

/// 主語 subject の法則 1 つ。
fn law(id: &str, subject: &str) -> String {
    format!("  - id: {id}\n    title: t\n    rationale: r\n    forbid: {{ kind: relation, subject: {subject}, predicate: depends_on, object: {{ role: stellar-core, layer: domain }} }}\n")
}

#[test]
fn ac_0018_08_subject() {
    let laws = [law("LAW-0001", "{ context: a, layer: domain }"), law("LAW-0002", "{ role: orbital }"), law("LAW-0003", "{ context: b }")].concat();
    let w = project("").with("spec/laws.yaml", &format!("format: sdh/laws@1\nlaws:\n{laws}")).on_disk();
    let domain = text(&w, DOMAIN);
    has(&domain, &["LAW-0001", "LAW-0002"]);
    has_not(&domain, &["LAW-0003"]);
    let application = text(&w, APPLICATION);
    has(&application, &["LAW-0002"]);
    has_not(&application, &["LAW-0001", "LAW-0003"]);
}

#[test]
fn ac_0018_09_forbid_text() {
    let w = project("").with("spec/laws.yaml", &format!("format: sdh/laws@1\nlaws:\n{}", law("LAW-0001", "{ context: a }"))).on_disk();
    has(&text(&w, DOMAIN), &["LAW-0001「t」：relation depends_on → layer=domain・role=stellar-core を禁じる。理由：r\n"]);
}

pub const MODEL: &str = "format: sdh/model@1
context: a
value_objects:
  - { name: Money, convention: { unit: JPY, scale: \"0\" } }
aggregates:
  - name: Order
    root: Order
    states: [draft, done]
    invariants:
      - { id: INV-0001, statement: 合計は 0 以上, rationale: r }
events:
  - { name: Paid, version: 2, published: true }
policies:
  - { id: POL-0001, name: Rounding, statement: 切り捨てる, rationale: r }
";

#[test]
fn ac_0018_10_elements() {
    let bill = "format: sdh/model@1\ncontext: b\naggregates:\n  - { name: Bill, root: Bill }\n";
    let w = project("").with("spec/contexts/a/model.yaml", MODEL).with("spec/contexts/b/model.yaml", bill).on_disk();
    let shown = text(&w, DOMAIN);
    has(&shown, &["集約 Order（状態：draft→done）", "不変条件 INV-0001：合計は 0 以上", "値オブジェクト Money（規約：scale=0・unit=JPY）"]);
    has(&shown, &["Paid（公開・バージョン 2）", "POL-0001 Rounding：切り捨てる"]);
    has_not(&shown, &["Bill"]);
}

pub const TRANSLATED: &str = "  - id: REL-0001
    upstream: b
    downstream: a
    pattern: customer-supplier
    carries: [Money]
    translations:
      - { id: TR-0001, value: Money, source: b, from: { unit: USD }, to: { unit: JPY }, rationale: r }
";

/// context を通る流れ。
pub fn flow(number: u32, title: &str, head: &str, context: &str) -> String {
    format!(
        "format: sdh/flow@1\nid: FLOW-000{number}\ntitle: {title}\n{head}carries: Money\nsteps:\n  - {{ context: {context} }}\nend_to_end:\n  - {{ id: E2E-000{number}, statement: 金額は変わらない{number}, rationale: r }}\n"
    )
}

#[test]
fn ac_0018_11_translation_flow() {
    let w = project(TRANSLATED)
        .with("spec/flows/FLOW-0001.yaml", &flow(1, "支払い", "", "a"))
        .with("spec/flows/FLOW-0002.yaml", &flow(2, "廃止", "status: deprecated\n", "a"))
        .with("spec/flows/FLOW-0003.yaml", &flow(3, "別", "", "b"))
        .on_disk();
    let shown = text(&w, DOMAIN);
    has(&shown, &["TR-0001（REL-0001）Money：unit=USD → unit=JPY", "FLOW-0001 支払い（運ぶ値 Money）", "通しの約束 E2E-0001：金額は変わらない1"]);
    has_not(&shown, &["FLOW-0002", "FLOW-0003"]);
}

/// 要求ごとに touches を決めた機能仕様。受入基準は、要求ごとに 1 つ。
fn feature(id: &str, status: &str, touches: &[&str]) -> String {
    let number = &id[5..];
    let requirement = |(i, t): (usize, &&str)| format!("  - {{ id: REQ-{number}-0{}, ears: 要求{}, rationale: r{t} }}\n", i + 1, i + 1);
    let acceptance = |(i, _): (usize, &&str)| format!("  - {{ id: AC@{number}-0{0}, requirement: REQ-{number}-0{0}, given: g, when: w, then: 結果{0} }}\n", i + 1);
    let requirements: String = touches.iter().enumerate().map(requirement).collect();
    let acceptance: String = touches.iter().enumerate().map(acceptance).collect();
    format!("format: sdh/feature@1\nid: {id}\ntitle: 機能\n{status}requirements:\n{requirements}acceptance:\n{acceptance}")
}

#[test]
fn ac_0018_12_touches() {
    let touches = [", touches: { context: a }", ", touches: { context: b, elements: [Order] }", ", touches: { context: b, elements: [Bill] }", ""];
    let w = project("").with("spec/contexts/a/model.yaml", MODEL).with("spec/features/FEAT-0001.yaml", &feature("FEAT-0001", "", &touches)).on_disk();
    let shown = text(&w, DOMAIN);
    has(&shown, &["REQ-0001-01 要求1\n    - AC-", "-0001-01：結果1\n", "REQ-0001-02 要求2\n    - AC-", "-0001-02：結果2\n"]);
    has_not(&shown, &["REQ-0001-03", "REQ-0001-04", "結果3", "結果4"]);
}

#[test]
fn ac_0018_13_deprecated() {
    let old = feature("FEAT-0001", "status: deprecated\n", &[", touches: { context: a }"]);
    let live = feature("FEAT-0002", "", &[", touches: { context: a }"]);
    let w = project("").with("spec/features/FEAT-0001.yaml", &old).with("spec/features/FEAT-0002.yaml", &live).on_disk();
    let shown = text(&w, DOMAIN);
    has(&shown, &["REQ-0002-01"]);
    has_not(&shown, &["REQ-0001-01"]);
}

#[test]
fn ac_0018_14_decisions() {
    let shown = text(&Workspace::from_case(EXAMPLE), ORDER);
    has(&shown, &["設計判断 ADR-0001「注文から決済のドメインを直接呼ばない」（spec/decisions/ADR-0001.md:3）。選ばなかった案：注文のドメイン層から決済のドメイン層を直接呼ぶ（決済の内部の変更が注文に波及するため）"]);
    has(&shown, &["設計判断 ADR-0002「クーポンは注文の集約にする」（spec/decisions/ADR-0002.md:3）。選ばなかった案：クーポンを独立したコンテキストにする（割引の計算が注文と切り離せないため）"]);
    has_not(&shown, &["ADR-0003", "ADR-0004", "ADR-0005"]);
}

pub const POLESTARS: &str = "format: sdh/polestars@1\npolestars:\n  - { pattern: 集約, path: src/a/domain/order.go }\n  - { pattern: 保存, path: src/a/infrastructure/db.go }\n";

#[test]
fn ac_0018_15_polestars() {
    let w = project("").with("spec/polestars.yaml", POLESTARS).on_disk();
    let shown = text(&w, DOMAIN);
    has(&shown, &["  - 集約：src/a/domain/order.go\n"]);
    has_not(&shown, &["保存", "src/a/infrastructure/db.go"]);
}

/// 要求 1 つと受入基準 1 つを持ち、a に触れる機能仕様。
pub fn touching_feature() -> String {
    feature("FEAT-0001", "", &[", touches: { context: a }"])
}

/// count 個の要求が a に触れる機能仕様。
pub fn long_feature(count: usize) -> String {
    let long = "長い文".repeat(40);
    let requirement = |i: usize| format!("  - {{ id: REQ-0001-{i:02}, ears: {long}{i:02}, rationale: r, touches: {{ context: a }} }}\n");
    let requirements: String = (1..=count).map(requirement).collect();
    format!("format: sdh/feature@1\nid: FEAT-0001\ntitle: 機能\nrequirements:\n{requirements}acceptance:\n  - {{ id: AC@0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }}\n")
}
