//! ファイルごとの約束を、人と AI が読む文字にする。

use std::collections::BTreeMap;

use crate::gate::domain::file_contract::FileContract;
use crate::specification::domain::context_map::{Relation, Translation};
use crate::specification::domain::model::{Event, Model};
use crate::specification::domain::project_law::{LawForbid, ProjectLaw};
use crate::verdict::presentation::report_text::decision_text;

const DOMAIN: &str = "domain";

/// 約束の全体。コンテキストが決まらなければ、その理由の 1 行だけにする。
pub fn contract_text(contract: &FileContract) -> String {
    let file = &contract.file;
    if contract.context_name().is_empty() {
        return if contract.in_scope {
            format!("{file}：検査範囲のコードですが、field.yaml の code.contexts のどれにも当てはまりません（コンテキストと層が決まらないので、法則で判定されません）\n")
        } else {
            format!("{file}：検査範囲（field.yaml の code）の外です。sdh の法則では判定されません\n")
        };
    }
    let model = contract.model;
    let sections = [
        section("依存してよい先：", dependencies(contract)),
        section("案件の法則（このファイルに当てはまるもの）：", laws(contract)),
        section("集約・値オブジェクト（同じ名前の型を、このコンテキストのコードに置く [MODEL-CODE-NAME]）：", model.map(named_types).unwrap_or_default()),
        events(model),
        section("方針：", model.iter().flat_map(|m| &m.policies).map(|p| format!("  - {} {}：{}", p.id, p.name, p.statement)).collect()),
        section("関係の変換（境界で値の規約を変える場所。これ以外の場所で規約を変えない）：", translations(contract)),
        section("このコンテキストを含む流れ：", flows(contract)),
        section("触れる要求と受入基準（テストの名前か直前のコメントに受入基準の ID を書く [AC-TEST]）：", requirements(contract)),
        section("手本コード（同じコンテキスト・層の手本）：", contract.polestars.iter().map(|p| format!("  - {}：{}", p.pattern, p.path)).collect()),
        section("設計判断（選ばなかった案を、もう一度提案しない）：", contract.decisions.iter().map(|d| format!("  - {}", decision_text(d))).collect()),
    ];
    belonging(contract) + &sections.concat()
}

/// 見出しと行。上に空行を入れる。行が無ければ、見出しも出さない。
fn section(heading: &str, lines: Vec<String>) -> String {
    if lines.is_empty() { String::new() } else { format!("\n{heading}\n{}\n", lines.join("\n")) }
}

/// 値があるときだけ、前後の文字を付けて書く。
fn with(before: &str, value: &str, after: &str) -> String {
    if value.is_empty() { String::new() } else { format!("{before}{value}{after}") }
}

/// 一覧が空でないときだけ、区切って並べ、前後の文字を付けて書く。
fn list(before: &str, values: &[String], separator: &str, after: &str) -> String {
    if values.is_empty() { String::new() } else { format!("{before}{}{after}", values.join(separator)) }
}

/// 規約（単位・端数処理など）を 1 行にする。
fn convention(values: &BTreeMap<String, String>) -> String {
    values.iter().map(|(key, value)| format!("{key}={value}")).collect::<Vec<_>>().join("・")
}

/// 1 行目：コンテキスト・層・役割。
fn belonging(contract: &FileContract) -> String {
    let title = with("（", contract.context.map_or("", |c| &c.title), "）");
    let role = with("・役割 ", contract.role(), "");
    let mut out = format!("{}：コンテキスト {}{title}・層 {}{role}\n", contract.file, contract.context_name(), contract.layer());
    if !contract.in_scope {
        out.push_str("  （注意：検査範囲の include・exclude の外なので、sdh check はこのファイルを読みません）\n");
    }
    out
}

/// 関係の一覧。other は、相手のコンテキストの名前。
fn relations<'a>(relations: impl Iterator<Item = &'a Relation>, other: fn(&Relation) -> &str) -> String {
    let one = |r: &Relation| format!("{}（{}、{}{}）", other(r), r.id, r.pattern, list("。運ぶ値 ", &r.carries, "・", ""));
    relations.map(one).collect::<Vec<_>>().join("、")
}

fn dependencies(contract: &FileContract) -> Vec<String> {
    let mut lines = vec![format!("  - 同じコンテキスト {} の中", contract.context_name())];
    let upstream = relations(contract.upstream(), |r| &r.upstream);
    if upstream.is_empty() {
        lines.push("  - ほかのコンテキストへの依存は、関係が宣言されていないので不可 [CONTEXT-BOUNDARY]".into());
    } else {
        lines.push(format!("  - 上流のコンテキスト：{upstream}。これ以外のコンテキストには依存しない [CONTEXT-BOUNDARY]"));
        lines.push("  - 上流のコンテキストのドメイン層の型は、その関係の運ぶ値にあるものだけを使う [CARRIES-TYPE]".into());
    }
    let downstream = relations(contract.downstream(), |r| &r.downstream);
    if !downstream.is_empty() {
        lines.push(format!("  - 下流（このコンテキストに依存してよい側）：{downstream}。下流には依存しない"));
    }
    lines.push(layer_rule(contract));
    lines
}

fn layer_rule(contract: &FileContract) -> String {
    let layer = contract.layer();
    if layer != DOMAIN {
        return format!("  - {layer} 層のコードに、ドメイン層から依存させない [LAYER-DIRECTION]");
    }
    let others: Vec<&str> = contract.context.iter().flat_map(|c| &c.layers).map(String::as_str).filter(|l| *l != DOMAIN).collect();
    let others = if others.is_empty() { "ほかの層".to_string() } else { others.join("・") };
    format!("  - ドメイン層なので、同じコンテキストでも {others} に依存しない。外の機能が要るなら、ドメイン層にインターフェースを置く [LAYER-DIRECTION]")
}

/// 法則が禁じること。object があれば、相手の条件を続ける。
pub fn forbidden(forbid: &LawForbid) -> String {
    format!("{} {}{}", forbid.kind, forbid.predicate, with(" → ", &convention(&forbid.object), ""))
}

fn laws(contract: &FileContract) -> Vec<String> {
    let one = |(law, forbid): &(&ProjectLaw, &LawForbid)| {
        format!("  - {}「{}」：{} を禁じる。理由：{}", law.id, law.title, forbidden(forbid), law.rationale)
    };
    contract.laws.iter().map(one).collect()
}

fn named_types(model: &Model) -> Vec<String> {
    let mut lines = vec![];
    for aggregate in &model.aggregates {
        lines.push(format!("  - 集約 {}{}", aggregate.name, list("（状態：", &aggregate.states, "→", "）")));
        lines.extend(aggregate.invariants.iter().map(|i| format!("    - 不変条件 {}：{}", i.id, i.statement)));
    }
    lines.extend(model.value_objects.iter().map(|v| format!("  - 値オブジェクト {}{}", v.name, with("（規約：", &convention(&v.convention), "）"))));
    lines
}

/// イベントの名前。公開しているものは、バージョンを付ける。
pub fn event_text(event: &Event) -> String {
    if event.published { format!("{}（公開・バージョン {}）", event.name, event.version) } else { event.name.clone() }
}

fn events(model: Option<&Model>) -> String {
    let names: Vec<String> = model.iter().flat_map(|m| &m.events).map(event_text).collect();
    if names.is_empty() { String::new() } else { format!("\nイベント：{}\n", names.join("、")) }
}

fn translations(contract: &FileContract) -> Vec<String> {
    let one = |(relation, t): (&Relation, &Translation)| {
        format!("  - {}（{}）{}：{} → {}", t.id, relation.id, t.value, convention(&t.from), convention(&t.to))
    };
    contract.translations().map(one).collect()
}

fn flows(contract: &FileContract) -> Vec<String> {
    let mut lines = vec![];
    for flow in &contract.flows {
        lines.push(format!("  - {} {}（運ぶ値 {}）", flow.id, flow.title, flow.carries));
        lines.extend(flow.end_to_end.iter().map(|e| format!("    - 通しの約束 {}：{}", e.id, e.statement)));
    }
    lines
}

fn requirements(contract: &FileContract) -> Vec<String> {
    let mut lines = vec![];
    for touching in &contract.requirements {
        let (feature, requirement) = (touching.feature, touching.requirement);
        lines.push(format!("  - {} {}：{} {}", feature.id, feature.title, requirement.id, requirement.ears));
        lines.extend(touching.acceptance.iter().map(|(id, then)| format!("    - {id}：{then}")));
    }
    lines
}
