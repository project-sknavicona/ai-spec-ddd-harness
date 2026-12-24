//! コードの依存の法則：LAYER-DIRECTION・CONTEXT-BOUNDARY・CARRIES-TYPE。
//! 根拠は、コード解析と AI の目視が見つけた依存で、1 件ごとに指摘を出す。

use std::collections::{BTreeMap, BTreeSet};

use crate::observation::domain::fact::{Fact, FactKind, Origin};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::context_map::Relation;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// コンテキスト・層の名前で、ドメイン層を表すもの。
const DOMAIN: &str = "domain";

/// コードか目視から分かった関係のうち、述語が当たるもの。
fn code_relations<'a>(input: &'a JudgeInput, predicate: &'a str) -> impl Iterator<Item = &'a Fact> {
    input.observed.facts.iter().filter(move |f| f.kind() == FactKind::Relation && f.predicate() == predicate && f.origin() != Origin::Spec)
}

/// コンテキストをまたぐ依存の、使う側と使われる側のコンテキスト。どちらかが分からないか、同じなら None。
fn crossing(fact: &Fact) -> Option<(&str, &str)> {
    let (user, used) = (fact.text("from_context"), fact.text("to_context"));
    (!user.is_empty() && !used.is_empty() && user != used).then_some((user, used))
}

fn relations(input: &JudgeInput) -> impl Iterator<Item = &Relation> {
    input.spec.context_map.iter().flat_map(|map| &map.value.relations)
}

/// LAYER-DIRECTION：ドメイン層のコードが、ほかの層のコードに依存していないか。
pub fn layer_direction(input: &JudgeInput) -> LawOutcome {
    let mut findings = vec![];
    for fact in code_relations(input, "depends_on").filter(|f| f.text("from_layer") == DOMAIN) {
        let layer = fact.text("to_layer");
        if layer.is_empty() || layer == DOMAIN {
            continue;
        }
        let message = format!("ドメイン層の {} が、{layer} 層の {} に依存しています", fact.subject(), fact.text("target"));
        let question = "ドメイン層がこのモジュールに依存する理由は何ですか。必要な操作をドメイン層のインターフェースとして置き、実装を外の層に移せますか";
        findings.push(Finding::error("LAYER-DIRECTION", message, question).based_on(fact));
    }
    LawOutcome { findings, ..Default::default() }
}

/// CONTEXT-BOUNDARY：別のコンテキストへの依存に、使う側を下流、使われる側を上流にする関係が宣言されているか。
pub fn context_boundary(input: &JudgeInput) -> LawOutcome {
    let declared: BTreeSet<(&str, &str)> = relations(input).map(|r| (r.downstream.as_str(), r.upstream.as_str())).collect();
    let mut findings = vec![];
    for fact in code_relations(input, "depends_on") {
        let Some((user, used)) = crossing(fact).filter(|pair| !declared.contains(pair)) else { continue };
        let (subject, target) = (fact.subject(), fact.text("target"));
        let message = format!("{subject}（{user}）が {target}（{used}）に依存していますが、{user} から {used} への関係が宣言されていません");
        let question = format!("{user} が {used} を必要とする理由は何ですか。関係として宣言しますか、それとも既にある関係を通して受け取れますか");
        findings.push(Finding::error("CONTEXT-BOUNDARY", message, question).based_on(fact));
    }
    LawOutcome { findings, ..Default::default() }
}

/// CARRIES-TYPE：別のコンテキストのドメイン層の型を使うとき、その型が関係の運ぶ値（carries）にあるか。
/// 関係の無い依存は CONTEXT-BOUNDARY が指摘するので、ここでは見ない。上流の application 層を呼ぶことは、値を運ぶことに数えない。
pub fn carries_type(input: &JudgeInput) -> LawOutcome {
    const LAW: &str = "CARRIES-TYPE";
    let mut carried: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for relation in relations(input) {
        carried.entry((&relation.downstream, &relation.upstream)).or_default().extend(relation.carries.iter().map(String::as_str));
    }
    let mut out = LawOutcome::default();
    for fact in code_relations(input, "uses_type").filter(|f| f.text("to_layer") == DOMAIN) {
        let Some((user, used)) = crossing(fact) else { continue };
        let name = fact.text("type");
        if carried.get(&(user, used)).is_none_or(|values| values.contains(name)) {
            continue;
        }
        let (subject, target) = (fact.subject(), fact.text("target"));
        let message = format!(
            "{subject}（{user}）が {target}（{used}）の型 {name} を使っていますが、{user} から {used} への関係の運ぶ値（carries）に {name} がありません"
        );
        let question = format!(
            "{name} は {used} から {user} へ渡す値ですか。渡すなら関係の carries に追加しますか。渡さないなら、{user} の型に変換して受け取れますか"
        );
        out.findings.push(Finding::error(LAW, message, question).based_on(fact));
    }
    let unread = languages_without_type_references(input);
    if !carried.is_empty() && !unread.is_empty() {
        let what = format!("{} のコードの型の参照（{LAW}）", unread.into_iter().collect::<Vec<_>>().join("・"));
        out.unobserved.push(Unobserved::new(what, "型の参照を読めるのは Go のコード解析だけ"));
    }
    out
}

/// 検査範囲のコードの言語のうち、型の参照を読めないもの。Go のコードは is_package で観測されるので、入らない。
fn languages_without_type_references(input: &JudgeInput) -> BTreeSet<&str> {
    let units = input.observed.facts.iter().filter(|f| f.kind() == FactKind::Component && f.predicate() == "is_unit" && f.origin() != Origin::Spec);
    units.map(|f| f.text("lang")).collect()
}
