//! 戦術設計と機能仕様の要判断事項と、共通の理由。

use regex::Regex;

use super::super::support::spec_project::SpecProject;
use super::example::{
    POLESTARS, feature, feature_rule, flow, invariants, reasons, requirement, requirements, saying, using_payment,
    with_model_record, with_polestars,
};
use super::{ALSO, FEATURE, MODEL, evidence, items, keys, keys_of, only, points, points_of};

fn model_keys(project: &SpecProject) -> Vec<String> {
    keys(&points(project, "model"))
}

#[test]
fn ac_0015_24_model() {
    let with_policy = |invariant: &str, policy: &str| {
        let policy = format!("aggregates:\npolicies:\n  - {{ id: POL-0001, name: Pol, statement: s, rationale: {policy:?} }}\n");
        let (head, list) = policy.split_once('\n').unwrap();
        // 集約の前に、方針を書く
        reasons(&[invariant]).replacing(MODEL, "aggregates:\n", &format!("{list}{head}\n"))
    };
    assert_eq!(model_keys(&with_policy("", "")), ["M1:inv-INV-0001"]);
    assert_eq!(model_keys(&with_policy("r", "")), ["M1:pol-POL-0001"]);
    assert_eq!(model_keys(&with_policy("r", "s")), [""; 0]);
}

#[test]
fn ac_0015_25_model() {
    let project = invariants(&[("INV-0001", "旧版と同じ"), ("INV-0002", "旧版と同じ"), ("INV-0003", "旧版と同じ"), ("INV-0009", "監査の求め"), ("INV-0010", "")]);
    let found = points(&project, "model");
    assert_eq!(keys_of(&found, "M2"), ["M2:inv-INV-0009"]);
    assert_eq!(items(only(&found, "M2")), ["INV-0009　ルール：合計は正しい"]);
    assert_eq!(items(only(&found, "M1")), ["INV-0010"]);
}

#[test]
fn ac_0015_26_model() {
    let project = with_polestars(reasons(&["r"]));
    assert_eq!(keys(&points_of(&with_model_record(&project, &[POLESTARS]), "model")), ["M3:sec-polestars"]);
    assert_eq!(points_of(&with_model_record(&project, &[]), "model"), []);
    assert_eq!(points(&project, "model"), []);
}

#[test]
fn ac_0015_27_model() {
    assert_eq!(model_keys(&reasons(&["旧版と同じ"; 3])), ["M4:sheet-summary"]);
    assert_eq!(model_keys(&reasons(&["一", "二", "三"])), [""; 0]);
}

#[test]
fn ac_0015_28_model() {
    let of = |supplement: &str| points(&reasons(&["旧版と同じ", &format!("旧版と同じ。{supplement}"), "旧版と同じ"]), "model");
    let decided = of("上限は 5 件に決めた");
    assert_eq!(keys(&decided), ["M4:sheet-summary", "M5:inv-INV-0002"]);
    assert_eq!(items(&decided[0]), ["INV-0001（不変条件）　合計は正しい", "INV-0003（不変条件）　合計は正しい"]);
    assert_eq!(items(&decided[1]), ["INV-0002（不変条件）　決定：上限は 5 件に決めた"]);
    let later = of("後で決めておける");
    assert_eq!((keys(&later), later[0].items.len()), (vec!["M4:sheet-summary".to_string()], 3));
}

#[test]
fn ac_0015_29_feature() {
    let of = |reason: &str| feature_rule(&requirements(&["REQ-0001-01", "REQ-0001-02"].map(|id| requirement(id, "e", reason))), "R1");
    assert_eq!(of(""), ["R1:req-REQ-0001-01"]);
    assert_eq!(of("r"), [""; 0]);
}

#[test]
fn ac_0015_30_feature() {
    let list = ["REQ-0001-01", "REQ-0001-02"].map(|id| requirement(id, "e", "r"));
    let of = |acceptance: &[(&str, &str)]| feature_rule(&SpecProject::new().with(FEATURE, &feature("FEAT-0001", "", &list, acceptance)), "R2");
    assert_eq!(of(&[("AC@0001-01", "REQ-0001-01")]), ["R2:req-REQ-0001-02"]);
    assert_eq!(of(&[("AC@0001-01", "REQ-0001-01"), ("AC@0001-02", "REQ-0001-02")]), [""; 0]);
}

#[test]
fn ac_0015_31_feature() {
    // 流れの経路は main。main に関わる要求の数は、FEAT-0001 から順に 1・2・1・1
    let mut project = flow(SpecProject::new(), "FLOW-0001", &["main"], &[]);
    for (n, count) in (1..).zip([1, 2, 1, 1]) {
        let list: Vec<String> = (1..=count).map(|i| requirement(&format!("REQ-000{n}-0{i}"), "e", "r")).collect();
        project = project.with(&format!("spec/features/FEAT-000{n}.yaml"), &feature(&format!("FEAT-000{n}"), "", &list, &[]));
    }
    let found = points(&project, "feature");
    assert_eq!(keys_of(&found, "R3"), ["R3:feat-flows"]);
    let note = &only(&found, "R3").items[0].note;
    let shown: Vec<&str> = Regex::new("FEAT-[0-9]+").unwrap().find_iter(note).map(|id| id.as_str()).collect();
    assert_eq!(shown, ["FEAT-0002", "FEAT-0001", "FEAT-0003"]);
    assert!(note.contains("ほかに 1 件"));

    let one = |touches: &str| points(&flow(requirements(&[format!("id: REQ-0001-01, ears: e, rationale: r{touches}")]), "FLOW-0001", &["main"], &[]), "feature");
    assert!(only(&one(""), "R3").items[0].note.starts_with("経路のコンテキストに関わる機能はありません"));
    assert_eq!(keys_of(&one(", touches: { flows: [FLOW-0001] }"), "R3"), [""; 0]);
}

#[test]
fn ac_0015_32_feature() {
    let common = ["REQ-0001-01", "REQ-0001-02", "REQ-0001-03"].map(|id| requirement(id, "e", "旧版と同じ"));
    let of = |reason: &str| {
        let other = feature("FEAT-0002", "", &[requirement("REQ-0002-01", "e", reason)], &[]);
        feature_rule(&requirements(&common).with("spec/features/FEAT-0002.yaml", &other), "R4")
    };
    assert_eq!(of("監査の求め"), ["R4:req-REQ-0002-01"]);
    assert_eq!(of("旧版と同じ"), [""; 0]);
}

#[test]
fn ac_0015_33_feature() {
    let empty = "touches: { context: \"\", elements: [], flows: [], contracts: [] }";
    let list = ["id: REQ-0001-01, ears: e, rationale: r".to_string(), format!("id: REQ-0001-02, ears: e, rationale: r, {empty}")];
    let found = points(&requirements(&list), "feature");
    assert_eq!(keys_of(&found, "R5"), ["R5:req-REQ-0001-01"]);
    assert_eq!(items(only(&found, "R5")), ["REQ-0001-01", "REQ-0001-02"]);
    for touches in ["context: main", "elements: [INV-0001]", "flows: [FLOW-0001]", "contracts: [決済]"] {
        let one = format!("id: REQ-0001-01, ears: e, rationale: r, touches: {{ {touches} }}");
        assert_eq!(feature_rule(&requirements(&[one]), "R5"), [""; 0], "{touches}");
    }
}

#[test]
fn ac_0015_34_feature() {
    let of = |reasons: [&str; 3]| {
        let list: Vec<String> = (1..).zip(reasons).map(|(i, reason)| requirement(&format!("REQ-0001-0{i}"), "e", reason)).collect();
        feature_rule(&requirements(&list), "R6")
    };
    assert_eq!(of(["旧版と同じ"; 3]), ["R6:sheet-summary"]);
    assert_eq!(of(["一", "二", "三"]), [""; 0]);
}

#[test]
fn ac_0015_35_feature() {
    let found = points(&saying(&["パスワードを聞く", "NOPASSWD を書く"]), "feature");
    assert_eq!(keys_of(&found, "R7"), ["R7:req-REQ-0001-02"]);
    let point = only(&found, "R7");
    assert_eq!(items(point), ["REQ-0001-02（FEAT-0001・受入基準なし）【NOPASSWD】"]);
    assert!(evidence(point, "語を含むだけの要求").unwrap().starts_with("ほかに 1 件（"));
    for word in ["dangerously", "IS_SANDBOX", "NOPASSWD", "--privileged", "label=disable", "docker.sock"] {
        let found = points(&saying(&["秘密を渡す", &format!("{word} を使う")]), "feature");
        assert_eq!(keys_of(&found, "R7"), ["R7:req-REQ-0001-02"], "{word}");
        assert_eq!(only(&found, "R7").items.len(), 1, "{word}");
    }
    assert_eq!(feature_rule(&saying(&["一覧を出す"]), "R7"), [""; 0]);
}

#[test]
fn ac_0015_36_feature() {
    for word in ["トークン", "sudo", "パスワード", "秘密", "資格情報"] {
        assert_eq!(feature_rule(&saying(&[&format!("{word} を使う")]), "R7"), ["R7:req-REQ-0001-01"], "{word}");
    }
}

#[test]
fn ac_0015_37_feature() {
    let list = [("REQ-0001-01", "ADR-0001 に従う"), ("REQ-0001-02", "ADR-0001 に従う"), ("REQ-0001-03", "ADR-0001 に従う。ADR-0002 も見る")];
    let found = points(&requirements(&list.map(|(id, reason)| requirement(id, "e", reason))), "feature");
    assert_eq!(keys_of(&found, "R8"), ["R8:req-REQ-0001-03"]);
    assert_eq!(items(only(&found, "R6")), ["REQ-0001-01（要求）　e", "REQ-0001-02（要求）　e"]);
}

/// 補足に別の決定がある要素の説明では、本文の先頭の「要求：」「ルール：」を除く（0.9.19 と同じ）。
#[test]
fn labels_at_the_head_of_the_text_are_removed() {
    let list = [("REQ-0001-01", "旧版と同じ"), ("REQ-0001-02", "旧版と同じ"), ("REQ-0001-03", "旧版と同じ。上限は 5 件に決めた")];
    let found = points(&requirements(&list.map(|(id, reason)| requirement(id, "要求：ルール：一覧を出す", reason))), "feature");
    assert_eq!(only(&found, "R8").items[0].note, "本文：一覧を出す\n補足の全文：上限は 5 件に決めた");
}

#[test]
fn ac_0015_38_feature() {
    let of = |head: &str| {
        let second = feature("FEAT-0002", head, &[requirement("REQ-0002-01", "e", "r")], &[]);
        feature_rule(&saying(&["e"]).with("spec/features/FEAT-0002.yaml", &second), "R9")
    };
    assert_eq!(of(""), ["R9:why-FEAT-0002"]);
    assert_eq!(of("purpose: p\n"), [""; 0]);
}

#[test]
fn ac_0015_39_feature() {
    let of = |head: &str, contracts: &str| {
        let list = [requirement("REQ-0001-01", "e", "r"), format!("id: REQ-0001-02, ears: e, rationale: r, touches: {{ contracts: {contracts} }}")];
        feature_rule(&using_payment().with(FEATURE, &feature("FEAT-0001", head, &list, &[])), "R10")
    };
    assert_eq!(of("", "[]"), ["R10:req-REQ-0001-01"]);
    assert_eq!(of("status: deprecated\n", "[決済]"), ["R10:req-REQ-0001-01"]);
    assert_eq!(of("", "[決済]"), [""; 0]);
    assert_eq!(feature_rule(&using_payment(), "R10"), [""; 0]);
}

#[test]
fn ac_0015_74_feature() {
    let found = points(&saying(&["NOPASSWD を書く", "dangerously で始める", "NOPASSWD を消す"]), "feature");
    assert_eq!(keys_of(&found, "R7"), ["R7:req-REQ-0001-02"]);
    let ids: Vec<&str> = items(only(&found, "R7")).into_iter().map(|item| item.split('（').next().unwrap()).collect();
    assert_eq!(ids, ["REQ-0001-02", "REQ-0001-01", "REQ-0001-03"]);
    let mut words =
        ["dangerously", "IS_SANDBOX", "NOPASSWD", "--privileged", "label=disable", "docker.sock", "sudo", "パスワード", "秘密", "トークン", "資格情報"];
    let shown = format!("【{}】", words.join("・"));
    words.reverse();
    let all = points(&saying(&[&words.join("と")]), "feature");
    assert!(items(only(&all, "R7"))[0].ends_with(&shown));
}

#[test]
fn ac_0015_40_common() {
    assert_eq!(model_keys(&reasons(&["旧版と同じ。", "旧版と同じ。", "監査の求め"])), [""; 0]);
    assert_eq!(model_keys(&reasons(&["旧版と同じ。"; 3])), ["M4:sheet-summary"]);
}

#[test]
fn ac_0015_41_common() {
    let six = ["旧版と同じ", "旧版と同じ", "旧版と同じ", "一", "二", "三"];
    assert_eq!(model_keys(&reasons(&six)), ["M4:sheet-summary", "M2:inv-INV-0004"]);
    assert_eq!(model_keys(&reasons(&[&six[..], &["四"]].concat())), [""; 0]);
}

#[test]
fn ac_0015_42_common() {
    let found = points(&reasons(&["旧版と同じ。甲。", "旧版と同じ。乙。", "旧版と同じ。丙。"]), "model");
    assert_eq!(keys(&found), ["M4:sheet-summary"]);
    assert_eq!(evidence(&found[0], "共通の理由"), Some("旧版と同じ"));
    let notes: Vec<&str> = found[0].items.iter().map(|item| item.note.as_str()).collect();
    assert_eq!(notes, ["補足：甲。", "補足：乙。", "補足：丙。"]);
}

#[test]
fn ac_0015_75_common() {
    let (a, b) = ("A に合わせる", "B に合わせる");
    let found = points(&reasons(&[b, a, b, a, b, a]), "model");
    let ids = |rule| items(only(&found, rule)).into_iter().map(|item| &item[.."INV-0001".len()]).collect::<Vec<_>>();
    assert_eq!(evidence(only(&found, "M4"), "共通の理由"), Some(b));
    assert_eq!(ids("M4"), ["INV-0001", "INV-0003", "INV-0005"]);
    assert_eq!(ids("M2"), ["INV-0002", "INV-0004", "INV-0006"]);
}

#[test]
fn ac_0015_81_time_numbers() {
    // 理由の無い 2 件（M1）のうち 1 件を、変わった手本コード（M3）の項目にも書いてある
    let project = with_polestars(invariants(&[("INV-0X54G1A8-KEEP", ""), ("INV-0X54G1A9-KEEP", "")])).replacing(POLESTARS, "pattern: 集約", "pattern: INV-0X54G1A8-KEEP を守る集約");
    let found = points_of(&with_model_record(&project, &[POLESTARS]), "model");
    assert_eq!(keys(&found), ["M1:inv-INV-0X54G1A8-KEEP", "M3:sec-polestars"]);
    assert_eq!(evidence(&found[0], ALSO), Some("INV-0X54G1A8-KEEP（決めること 2 にも出ています）"));
    assert_eq!(evidence(&found[1], ALSO), Some("INV-0X54G1A8-KEEP（決めること 1 にも出ています）"));
}

#[test]
fn ac_0015_82_time_number_of_a_decision() {
    let project = reasons(&["ADR-0X54G1A8-ONE-WAY のとおり"; 3])
        .with("spec/decisions/ADR-0X54G1A8-ONE-WAY.md", "---\nformat: sdh/decision@1\nid: ADR-0X54G1A8-ONE-WAY\ntitle: 一方向にする\n---\n");
    let found = points(&project, "model");
    let want = "ADR-0X54G1A8-ONE-WAY：一方向にする（spec/decisions/ADR-0X54G1A8-ONE-WAY.md）";
    assert_eq!(evidence(only(&found, "M4"), "挙げている設計判断"), Some(want));
}
