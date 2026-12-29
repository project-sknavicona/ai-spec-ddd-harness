//! 詳細（spec/detail/FEAT-0001-SPECFORM.md）の「メッセージの一覧」の表の行ごとに、その誤りを 1 つ入れた案件を用意し、
//! 位置とメッセージを 1 文字ずつ比べる。表に行を足したら、ここにも案件を足さないと失敗する。

use regex::Regex;
use sdh::verdict::domain::input::JudgeInput;

use super::super::support::judging::{FormValue, input_of, input_on_disk, judged, of_law};
use super::references::{no_law, public_contract, with_laws, with_min_version};
use super::*;

const FLOW: &str = "spec/flows/FLOW-0001.yaml";
const FEATURE: &str = "spec/features/FEAT-0001.yaml";
const CHANGE: &str = "spec/changes/CHG-0001.yaml";
const OBSERVATION: &str = "spec/observations/OBS-0001.yaml";
const QUALITY: &str = "spec/strategic/quality.yaml";
const FIELD_FILE: &str = "spec/field.yaml";
const HARNESS_FILE: &str = "spec/harness.yaml";
const LAWS: &str = "spec/laws.yaml";

/// 表の行に対応する案件。
struct Case {
    /// 表の「場合」の欄（使える値の決まった項目は「項目の呼び名：調べる項目」）
    row: &'static str,
    project: SpecProject,
    /// 出る誤り「位置 メッセージ」。ほかの誤りは出ない。最後が `…` なら、その前までを比べる
    want: Vec<String>,
}

fn case(row: &'static str, project: SpecProject, want: &[&str]) -> Case {
    Case { row, project, want: want.iter().map(|w| real_ids(w)).collect() }
}

fn with_quality(target: &str) -> SpecProject {
    project().with(QUALITY, &format!("format: sdh/quality@1\ngoals:\n  - {{ id: QLT-0001, statement: s, {target} }}\n"))
}

fn relation(rest: &str) -> SpecProject {
    let map = format!(
        "{CONTEXT_MAP}  - name: shop\nrelations:\n  - id: REL-0001\n    upstream: main\n    downstream: shop\n    pattern: conformist\n{rest}"
    );
    project().with(MAP, &map).with(MODEL, "format: sdh/model@1\ncontext: main\nvalue_objects: [{ name: Money }]\n")
}

fn translation(value: &str, source: &str) -> SpecProject {
    relation(&format!(
        "    carries: [Money]\n    translations:\n      - {{ id: TR-0001, value: {value}, source: {source}, from: {{ a: b }}, to: {{ a: c }}, rationale: r }}\n"
    ))
}

fn decision(front: &str) -> SpecProject {
    project().with("spec/decisions/ADR-0001.md", &format!("---\n{front}---\n"))
}

fn child_ids(requirement: &str, acceptance: &str) -> SpecProject {
    let text = feature("FEAT-0001", "").replacen("REQ-0001-01", requirement, 1).replace("requirement: REQ-0001-01", &format!("requirement: {requirement}"));
    project().with(FEATURE, &text.replace("AC@0001-01", acceptance))
}

/// 読み込みと形。
fn form_cases() -> Vec<Case> {
    let title = |line: &str| project().feature("FEAT-0001", "").replacing(FEATURE, "title: t\n", line);
    vec![
        case("ファイルを読めない", project(), &[]),
        case("ファイルが空", project().with(LAWS, ""), &["spec/laws.yaml 中身が空です"]),
        case("YAML の文法の誤り", project().with(LAWS, "a: [\n"), &["spec/laws.yaml YAML として読めません：line …"]),
        case("ファイルの一番上が、キーと値の組でない", project().with(LAWS, "[]\n"), &[
            &format!("spec/laws.yaml:1 {NOT_MAP}"),
            "spec/laws.yaml:1 値の型が違います：line 1: cannot unmarshal !!seq into spec.Laws",
        ]),
        case("ADR の先頭の YAML が空", decision(""), &["spec/decisions/ADR-0001.md:1 先頭の YAML（--- で囲んだ部分）が空です"]),
        case("ADR の先頭の YAML の文法の誤り", decision("a: [\n"), &["spec/decisions/ADR-0001.md:1 先頭の YAML を読めません：line …"]),
        case("決まった保存場所でない YAML", project().with("spec/x.yaml", "a: 1\n"), &[
            "spec/x.yaml 決まった置き場所でない YAML です。検査されません（置き場所は 02 の「ファイルの置き方」）",
        ]),
        case("形式の種類は合い、バージョンが違う", project().with(LAWS, "format: sdh/laws@9\n"), &[
            "spec/laws.yaml:1 形式の版 \"sdh/laws@9\" は、この版の sdh コマンドでは読めません（読めるのは \"sdh/laws@1\"）。`sdh migrate` で移します",
        ]),
        case("形式の種類が違う", project().with(LAWS, "format: laws\n"), &[
            "spec/laws.yaml:1 format は \"sdh/laws@1\" でなければなりません（今は \"laws\"）",
        ]),
        case("別名を使った", project().feature("FEAT-0001", "status: &s live\npurpose: *s\n"), &[
            "spec/features/FEAT-0001.yaml:5 purpose：YAML の別名（*）は使えません",
            "spec/features/FEAT-0001.yaml:5 値の型が違います：line 5: cannot unmarshal !!alias into string",
        ]),
        case("形式に無い項目", title("title: t\n\"a\\\"b\": 1\n"), &["spec/features/FEAT-0001.yaml:4 ファイルの先頭：不明な項目 \"a\\\"b\" があります"]),
        case("同じ項目が 2 回", title("title: t\ntitle: u\n"), &["spec/features/FEAT-0001.yaml:4 ファイルの先頭：項目 \"title\" が 2 回あります"]),
        case("必須の項目が無いか空", title(""), &["spec/features/FEAT-0001.yaml:1 ファイルの先頭：必須の項目 \"title\" がありません"]),
        case("値の型が違う（表のある型）", project().touching("[1]"), &[
            "spec/features/FEAT-0001.yaml:8 値の型が違います：line 8: cannot unmarshal !!seq into spec.Touches",
        ]),
        case("値の型が違う（ほかの型で、1 つの値を書いた）", with_quality("threshold: { min: 高い }"), &[
            "spec/strategic/quality.yaml:3 値の型が違います：line 3: cannot unmarshal !!str `高い` into float64",
        ]),
        case("値の型が違う（ほかの型で、一覧・組・別名を書いた）", with_quality("unit: { a: 1 }"), &[
            "spec/strategic/quality.yaml:3 値の型が違います：line 3: cannot unmarshal !!map into string",
        ]),
    ]
}

/// 値と書き方。
fn value_cases() -> Vec<Case> {
    let operation = "aggregates:\n  - name: Order\n    commands:\n      - name: pay\n        to: paid\n";
    vec![
        case("status が draft か approved", project().feature("FEAT-0001", "status: approved\n"), &[&format!(
            "spec/features/FEAT-0001.yaml:2 status \"approved\" {STATUS_NOTE}"
        )]),
        case("一覧に無い値", project().feature("FEAT-0001", "status: old\n"), &[
            "spec/features/FEAT-0001.yaml:2 status \"old\" は使えません（使えるのは live・deprecated）",
        ]),
        case("目視で読む言語に拡張子が無い", with_code("  readers: [{ lang: abap, by: visual }]\n"), &[
            "spec/field.yaml 目視で読む言語 \"abap\" には、ファイルの拡張子（extensions）が必要です",
        ]),
        case("法則の選び方", project().with(LAWS, &law("relation", "{ name: a }", "{}")), &[
            "spec/laws.yaml:3 subject の選び方 \"name\" は使えません（使えるのは context・role・layer）",
        ]),
        case("一人で通す工程の名前", with_review("{ solo: { stages: [field], trusted: [a] } }"), &[
            "spec/harness.yaml review.solo.stages の \"field\" は使えません（使えるのは model・feature・verify・change）",
        ]),
        case("信頼する作者が空", with_review("{ solo: { stages: [model], trusted: [\"\"] } }"), &[
            "spec/harness.yaml review.solo.trusted に、空の値があります（git の user.email を書く）",
        ]),
        case("一人で通す条件の数が負", with_review("{ solo: { stages: [model], trusted: [a], max_rounds: -2 } }"), &[
            "spec/harness.yaml review.solo.max_rounds は 0 以上の数です",
        ]),
        case("見直しの目安の数が負", with_review("{ rework: { max_stages: -2 } }"), &["spec/harness.yaml review.rework.max_stages は 0 以上の数です"]),
        case("見直しの目安の百分率が範囲の外", with_review("{ rework: { root_percent: -1 } }"), &[
            "spec/harness.yaml review.rework.root_percent は 0 から 100 までの数（百分率）です",
        ]),
        case("min_tool_version の形", with_min_version("min_tool_version: \"1\"\n"), &[
            "spec/harness.yaml min_tool_version \"1\" の形が違います（例：0.1.0）",
        ]),
        case("sdh が古い", with_min_version("min_tool_version: 1.0.0\n"), &[
            "spec/harness.yaml sdh コマンドの版 0.9.19 は、min_tool_version 1.0.0 より古いので使えません",
        ]),
        case("from か to の片方だけ", project().with(MODEL, &format!("format: sdh/model@1\ncontext: main\n{operation}")), &[
            "spec/contexts/main/model.yaml:6 集約 Order の操作 pay に to だけがあります。遷移は from（遷移元）と to（遷移先）の両方を書きます（from がありません）",
        ]),
        case("流れのステップに via が無い", project().with(FLOW, &flow("", "[{ context: main }, { context: main }]")), &[
            "spec/flows/FLOW-0001.yaml 流れの 2 番目のステップ（main）に via がありません",
        ]),
        case("しきい値が空", with_quality("threshold: {}"), &["spec/strategic/quality.yaml:3 QLT-0001 のしきい値（threshold）に min も max もありません"]),
        case("しきい値の min と max が逆", with_quality("threshold: { min: 2.5, max: 1 }"), &[
            "spec/strategic/quality.yaml:3 QLT-0001 のしきい値は、min（2.5）が max（1）より大きくなっています",
        ]),
    ]
}

/// 「項目の呼び名」の表の行ごとの案件。行は「調べる項目」の欄。
fn label_cases() -> Vec<Case> {
    let status = |at: &str| format!("{at} status \"old\" は使えません（使えるのは live・deprecated）");
    let one = |at: &str, what: &str, allowed: &str| format!("{at} {what} \"old\" は使えません（使えるのは {allowed}）");
    let roles = "stellar-core・orbital";
    let basis = "law・contract・standard・internal-rule・decision";
    let map_line = |n: usize| format!("{MAP}:{n}");
    vec![
        case("コンテキストの status と role", project().with(MAP, &format!("{CONTEXT_MAP}    status: old\n    role: old\n")), &[
            &status(&map_line(3)),
            &one(&map_line(3), "role", roles),
        ]),
        case("関係・流れ・機能仕様・目標の status", relation("    status: old\n"), &[&status(&map_line(6))]),
        case("関係・流れ・機能仕様・目標の status", project().with(FLOW, &flow("status: old\n", "[{ context: main }]")), &[&status("spec/flows/FLOW-0001.yaml:2")]),
        case("関係・流れ・機能仕様・目標の status", project().feature("FEAT-0001", "status: old\n"), &[&status("spec/features/FEAT-0001.yaml:2")]),
        case("関係・流れ・機能仕様・目標の status", with_quality("status: old"), &[&status("spec/strategic/quality.yaml:3")]),
        case("案件の法則の subject と object の role", project().with(LAWS, &law("state", "{ role: old }", "{ role: old }")), &[
            &one("spec/laws.yaml:3", "role", roles),
            &one("spec/laws.yaml:3", "role", roles),
        ]),
        case(
            "検査範囲の readers の by・lang（by が telescope のとき）・encoding・format（lang が netcobol のとき）",
            with_code("  readers:\n    - { lang: a, by: old }\n    - { lang: old, by: telescope, encoding: old }\n    - { lang: netcobol, by: telescope, format: old }\n"),
            &[
                &one(FIELD_FILE, "readers の by", "telescope・visual"),
                &one(FIELD_FILE, "コード解析で読む言語", "go・java・typescript・python・netcobol・rust・cedar"),
                &one(FIELD_FILE, "encoding", "utf-8・shift_jis・euc-jp"),
                &one(FIELD_FILE, "NetCOBOL の format", "fixed・free"),
            ],
        ),
        case("関係の pattern", relation("").replacing(MAP, "conformist", "old"), &[&one(
            &map_line(6),
            "pattern",
            "customer-supplier・conformist・anticorruption-layer・open-host-service・published-language・shared-kernel・partnership・separate-ways",
        )]),
        case("変換の source", translation("Money", "old"), &[&one(&map_line(12), "source", "raw・upstream")]),
        case("根拠の kind", project().with(MODEL, &invariant("        basis: [{ kind: old, ref: r }]\n")), &[&one(&format!("{MODEL}:6"), "basis の kind", basis)]),
        case("案件の法則の forbid の kind", project().with(LAWS, &law("old", "{ layer: a }", "{}")), &[&one(
            "spec/laws.yaml:3",
            "forbid の kind",
            "component・relation・capability・state・effect・authority・contract・convention・translation・runtime・trace",
        )]),
        case("変更要求の kind と cause", project().with(CHANGE, &change("old", "[x]", "[main]", "cause: old\n")), &[
            &one("spec/changes/CHG-0001.yaml:2", "kind", "add・modify・shrink・remove"),
            &one("spec/changes/CHG-0001.yaml:2", "cause", "environment・learning・correction"),
        ]),
    ]
}

/// ID と参照。
fn id_cases() -> Vec<Case> {
    let form = "（FLOW-<番号>。番号は、sdh new が付ける 8 文字か、4 桁以上の数字。後ろに -<英大文字のキーワード> を付けてよい）";
    let child = "-<機能仕様の番号>-<2 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）";
    let with_id = |id: &str| project().with(&format!("spec/flows/{id}.yaml"), &flow("", "[{ context: main }]").replace("FLOW-0001", id));
    let two = |second: &str| {
        let text = "format: sdh/model@1\ncontext: main\npolicies:\n  - { id: POL-0001, name: A, statement: s, rationale: r }\n  - { id: SECOND, name: B, statement: s, rationale: r }\n";
        project().with(MODEL, &text.replace("SECOND", second))
    };
    let steps = |steps: &str| relation("    carries: [Money]\n").with(FLOW, &flow("", steps));
    vec![
        case("ID の形", with_id("FLOW-01"), &[&format!("spec/flows/FLOW-01.yaml:2 ID \"FLOW-01\" の形が違います{form}")]),
        case("要求と受入基準の ID の形", child_ids("REQ-01", "AC@01"), &[
            &format!("spec/features/FEAT-0001.yaml:5 ID \"REQ-01\" の形が違います（REQ{child}"),
            &format!("spec/features/FEAT-0001.yaml:7 ID \"AC@01\" の形が違います（AC{child}"),
        ]),
        case("ID の種類", two("INV-0002"), &["spec/contexts/main/model.yaml:5 ID \"INV-0002\" の種類が違います（ここでは POL-）"]),
        case("親の番号", child_ids("REQ-0002-01", "AC@0001-01"), &[
            "spec/features/FEAT-0001.yaml:5 ID \"REQ-0002-01\" の番号が、機能仕様 FEAT-0001 の番号と揃っていません",
        ]),
        case("ファイル名", project().with(FLOW, &flow("", "[{ context: main }]").replace("FLOW-0001", "FLOW-0002")), &[
            "spec/flows/FLOW-0001.yaml:2 ファイル名 \"FLOW-0001.yaml\" と ID \"FLOW-0002\" が揃っていません",
        ]),
        case("ID の重なり", two("POL-0001"), &["spec/contexts/main/model.yaml:5 ID \"POL-0001\" が重複しています（最初は spec/contexts/main/model.yaml:4）"]),
        case("番号の重なり", two("POL-0001-B"), &["spec/contexts/main/model.yaml:5 番号 POL-0001 を、キーワードを変えて 2 度使っています（POL-0001・POL-0001-B）"]),
        case("コンテキストの重なり", project().with(MAP, &format!("{CONTEXT_MAP}  - name: main\n")), &[
            "spec/strategic/context-map.yaml:4 コンテキスト \"main\" が重複しています",
        ]),
        case("値オブジェクトの重なり", project().with(MODEL, "format: sdh/model@1\ncontext: main\nvalue_objects: [{ name: A }, { name: A }]\n"), &[
            "spec/contexts/main/model.yaml 値オブジェクト \"A\" が重複しています",
        ]),
        case(
            "公開契約の重なり",
            project().with(MAP, &format!("{CONTEXT_MAP}{}", public_contract("API") + "  - { name: API, kind: k, items: [{ name: a, description: d, data: d, change_risk: c }] }\n")),
            &["spec/strategic/context-map.yaml:8 公開契約 \"API\" が重複しています（external_contracts・external・public_contracts を通して、違う名前にします）"],
        ),
        case("無いコンテキスト", project().touching("{ context: none }"), &[
            "spec/features/FEAT-0001.yaml:5 コンテキスト \"none\" は context-map.yaml にありません",
        ]),
        case("フォルダー名", project().with("spec/contexts/shop/model.yaml", "format: sdh/model@1\ncontext: main\n"), &[
            "spec/contexts/shop/model.yaml context \"main\" が、置き場所のフォルダー名 \"shop\" と違います",
        ]),
        case("当たる法則が無い", with_laws("NOPE"), &[no_law("NOPE").strip_prefix("SPEC-ID ").unwrap()]),
        case(
            "無い層",
            with_code("  contexts: [{ match: \"a/**\", context: main, layer: app }]\n").with(MAP, &format!("{CONTEXT_MAP}    layers: [domain]\n")),
            &["spec/field.yaml 層 \"app\" は、コンテキスト \"main\" の layers にありません"],
        ),
        case("無い値オブジェクト", relation("    carries: [Yen]\n"), &["spec/strategic/context-map.yaml:6 値オブジェクト \"Yen\" は、どのモデルにもありません"]),
        case("変換の値", translation("Yen", "raw"), &["spec/strategic/context-map.yaml:12 変換の値 \"Yen\" は、関係 REL-0001 の carries にありません"]),
        case("最初のステップの via", steps("[{ context: main, via: REL-0001 }]"), &["spec/flows/FLOW-0001.yaml 流れの最初のステップに via は書けません"]),
        case("無い関係", steps("[{ context: main }, { context: shop, via: REL-0009 }]"), &["spec/flows/FLOW-0001.yaml 関係 \"REL-0009\" は context-map.yaml にありません"]),
        case("関係の向き", steps("[{ context: shop }, { context: main, via: REL-0001 }]"), &[
            "spec/flows/FLOW-0001.yaml 関係 REL-0001 は shop → main を結んでいません（main → shop です）",
        ]),
        case("無い流れ", project().touching("{ flows: [FLOW-0009] }"), &["spec/features/FEAT-0001.yaml:5 流れ \"FLOW-0009\" はありません"]),
        case("無い要素", project().with(CHANGE, &change("add", "[x]", "[Nope]", "")), &["spec/changes/CHG-0001.yaml:2 要素 \"Nope\" は仕様にありません"]),
        case("無い公開契約", project().touching("{ contracts: [Nope] }"), &[
            "spec/features/FEAT-0001.yaml:5 公開契約 \"Nope\" はありません（field.yaml の external_contracts か、context-map.yaml の external・public_contracts に書いた名前を書きます）",
        ]),
        case("無い要求", project().feature("FEAT-0001", "").replacing(FEATURE, "requirement: REQ-0001-01", "requirement: REQ-0001-02"), &[
            "spec/features/FEAT-0001.yaml:7 要求 \"REQ-0001-02\" は、この機能仕様にありません",
        ]),
        case("無い手本コード", project().with("spec/polestars.yaml", "format: sdh/polestars@1\npolestars: [{ pattern: p, path: a.rs }]\n"), &[
            "spec/polestars.yaml 手本コードのファイル \"a.rs\" がありません",
        ]),
        case("無い観測記録", project().with(CHANGE, &change("add", "[OBS-0009]", "[main]", "")), &["spec/changes/CHG-0001.yaml:2 観測記録 \"OBS-0009\" はありません"]),
        case("無いストーリー", project().feature("FEAT-0001", "stories: [STORY-0009]\n"), &["spec/features/FEAT-0001.yaml:2 ストーリー \"STORY-0009\" はありません"]),
        case("無い目標", project().with(OBSERVATION, &observation("measurements: [{ target: OPS-0009, value: 1 }]\n")), &[
            "spec/observations/OBS-0001.yaml:2 目標 \"OPS-0009\" は quality.yaml・operations.yaml にありません",
        ]),
        case("ADR の関わるもの", decision("format: sdh/decision@1\nid: ADR-0001\ntitle: t\nrelates_to: [Nope]\n"), &[
            "spec/decisions/ADR-0001.md:3 関わるもの \"Nope\" は、法則にも仕様の要素にもありません",
        ]),
    ]
}

/// 必ず要るファイルが無い案件。
fn without_harness() -> Case {
    let mut p = SpecProject::new();
    p.remove(HARNESS_FILE);
    case("必ず要るファイルが無い", p, &["spec/harness.yaml spec/harness.yaml がありません"])
}

/// 「メッセージの一覧」の表の行（見出し、1 列目、2 列目）。
fn rows(detail: &str) -> Vec<(String, String, String)> {
    let list = detail.split("\n## ").find(|s| s.starts_with("メッセージの一覧")).expect("「メッセージの一覧」の節");
    let mut heading = String::new();
    let mut out = vec![];
    for line in list.lines() {
        if let Some(h) = line.strip_prefix("### ") {
            heading = h.to_string();
        } else if line.starts_with("「項目の呼び名」") {
            heading = "項目の呼び名".into();
        }
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
        if line.starts_with("| ") && !["場合", "項目の呼び名"].contains(&cells[0]) {
            out.push((heading.clone(), cells[0].to_string(), cells[1].to_string()));
        }
    }
    out
}

/// 表のメッセージ（`<…>` は、その場で決まる値）に当てはまるか。
fn matches_template(cell: &str, message: &str) -> bool {
    let (mark, rest) = if let Some(rest) = cell.strip_prefix("``") { ("``", rest) } else { ("`", cell.strip_prefix('`').unwrap()) };
    let template = &rest[..rest.find(mark).unwrap()];
    let placeholder = Regex::new("<[^>]+>").unwrap();
    let fixed: Vec<String> = placeholder.split(template).map(regex::escape).collect();
    Regex::new(&format!("(?s)^{}$", fixed.join(".+?"))).unwrap().is_match(message)
}

/// 判定した指摘が、見つけた誤り found（「法則 位置 メッセージ」）と 1 件ずつ対応し、ほかの値が「指摘の値」の表と同じことを確かめる。
fn verify_values(law: &str, input: &JudgeInput, found: &[String]) {
    let report = judged(input);
    let want = FormValue::of(law);
    let findings = of_law(&report, law);
    for finding in &findings {
        assert_eq!(FormValue::found(finding), want, "{}", finding.message);
    }
    let mut shown: Vec<String> = findings.iter().map(|f| format!("{law} {} {}", f.trace.join("・"), f.message)).collect();
    shown.sort();
    assert_eq!(shown, found);
}

/// 案件に出た誤りが、期待と一致することを確かめ、出たメッセージを返す。
fn verify(law: &str, case: &Case) -> Vec<String> {
    let mut found = case.project.found();
    found.sort();
    let mut want: Vec<String> = case.want.iter().map(|w| format!("{law} {w}")).collect();
    want.sort();
    assert_eq!(found.len(), want.len(), "{}", case.row);
    for (found, want) in found.iter().zip(&want) {
        match want.strip_suffix('…') {
            Some(head) => assert!(found.starts_with(head), "{}: {found}", case.row),
            None => assert_eq!(found, want, "{}", case.row),
        }
    }
    verify_values(law, &input_of(&case.project), &found);
    found.iter().map(|line| line.splitn(3, ' ').nth(2).unwrap().to_string()).collect()
}

#[test]
fn ac_0001_52_every_message_in_the_detail() {
    let detail = repo_file("spec/detail/FEAT-0001-SPECFORM.md");
    let rows = rows(&detail);
    println!("実際: 表の行={}", rows.len());
    let mut form = form_cases();
    form.push(without_harness());
    let groups = [
        ("読み込みと形（SPEC-SCHEMA）", "SPEC-SCHEMA", form),
        ("値と書き方（SPEC-SCHEMA）", "SPEC-SCHEMA", value_cases()),
        ("項目の呼び名", "SPEC-SCHEMA", label_cases()),
        ("ID と参照（SPEC-ID）", "SPEC-ID", id_cases()),
    ];
    let headings: BTreeSet<&str> = rows.iter().map(|(heading, ..)| heading.as_str()).collect();
    assert_eq!(headings, groups.iter().map(|(heading, ..)| *heading).collect());
    for (heading, law, cases) in &groups {
        let is_label = *heading == "項目の呼び名";
        let in_table: Vec<(&str, &str)> =
            rows.iter().filter(|(h, ..)| h == heading).map(|(_, first, second)| if is_label { (second.as_str(), first.as_str()) } else { (first.as_str(), second.as_str()) }).collect();
        let covered: BTreeSet<&str> = cases.iter().map(|c| c.row).collect();
        assert_eq!(covered, in_table.iter().map(|(row, _)| *row).collect(), "{heading}：表の行と案件が 1 対 1 でない");
        for (row, cell) in in_table {
            let messages: Vec<String> = cases.iter().filter(|c| c.row == row).flat_map(|c| verify(law, c)).collect();
            if row == "ファイルを読めない" {
                // フォルダーに同じ名前を付けて読めなくする。メモリーの中の案件では作れない
                let w = project().on_disk();
                std::fs::create_dir(w.join(LAWS)).unwrap();
                let found = lines(&load(w.path()).unwrap().all_problems("0.9.19"));
                assert_eq!(found.len(), 1);
                assert!(matches_template(cell, found[0].strip_prefix("SPEC-SCHEMA spec/laws.yaml ").unwrap()), "{found:?}");
                verify_values(law, &input_on_disk(w.path()), &found);
            } else if is_label {
                for label in cell.split('・') {
                    let head = format!("{} \"", label.trim_matches('`'));
                    assert!(messages.iter().any(|m| m.starts_with(&head)), "{row}：{label} の案件が無い");
                }
            } else {
                assert!(messages.iter().any(|m| matches_template(cell, m)), "{row}：表のメッセージと違う {messages:?}");
            }
        }
    }
}
