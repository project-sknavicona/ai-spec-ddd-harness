//! 案件の法則（spec/laws.yaml）：禁じた形に当たる観測事実を指摘する。

use std::collections::BTreeMap;

use crate::foundation::domain::path::match_path;
use crate::observation::domain::fact::{Fact, Origin};
use crate::specification::domain::project_law::{LawForbid, ProjectLaw};
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// 対象の選び方。項目（context・role・layer・target）と値の組。
type Selector = BTreeMap<String, String>;

/// 検査範囲が選んだ案件の法則を、書いた順に判定する。
pub fn check(input: &JudgeInput) -> LawOutcome {
    let Some(laws) = &input.spec.laws else { return LawOutcome::default() };
    let selected = input.spec.selected_laws();
    let contexts = input.spec.context_map.iter().flat_map(|map| &map.value.contexts);
    let roles = Roles(contexts.map(|c| (c.name.as_str(), c.role.as_str())).collect());
    let mut findings = vec![];
    for law in laws.value.laws.iter().filter(|law| selected.contains(&format!("project/{}", law.id))) {
        let Some(forbid) = &law.forbid else { continue };
        let place = input.spec.position_of_id(&law.id, &laws.path).to_string();
        let mut hits: Vec<&Fact> = input.observed.facts.iter().filter(|fact| roles.forbids(forbid, fact)).collect();
        hits.sort_by_key(|fact| fact.source());
        findings.extend(hits.into_iter().map(|fact| {
            let mut finding = Finding::error(&law.id, message(law, fact), question(law)).based_on(fact);
            finding.trace.push(place.clone());
            finding
        }));
    }
    LawOutcome { findings, ..Default::default() }
}

fn message(law: &ProjectLaw, fact: &Fact) -> String {
    let target = match fact.text("target") {
        "" => String::new(),
        target => format!(" → {target}"),
    };
    let origin = match fact.origin() {
        Origin::Spec => "仕様",
        Origin::Telescope => "コード",
        Origin::Visual => "目視",
    };
    format!("{}「{}」に反しています：{}{target}（{origin}）", law.id, law.title, fact.subject())
}

fn question(law: &ProjectLaw) -> String {
    if law.question.is_empty() {
        format!("「{}」に反してよい理由はありますか。あるなら、例外として ADR に残しますか", law.title)
    } else {
        law.question.clone()
    }
}

/// コンテキストごとの役割。
struct Roles<'a>(BTreeMap<&'a str, &'a str>);

impl Roles<'_> {
    /// 観測事実が、法則の禁じた形に当たるか。object を書いていなければ、行き先は問わない。
    fn forbids(&self, forbid: &LawForbid, fact: &Fact) -> bool {
        let first = |keys: [&str; 2]| keys.into_iter().map(|key| fact.text(key)).find(|value| !value.is_empty()).unwrap_or("");
        fact.kind().name() == forbid.kind
            && fact.predicate() == forbid.predicate
            && self.selects(&forbid.subject, first(["from_context", "context"]), first(["from_layer", "layer"]))
            && (forbid.object.is_empty() || self.selects_object(&forbid.object, fact))
    }

    /// 行き先を選ぶ。target だけなら、コンテキストに属さない行き先（標準ライブラリなど）にも当たる。
    fn selects_object(&self, object: &Selector, fact: &Fact) -> bool {
        let mut place = object.clone();
        let target = place.remove("target");
        target.is_none_or(|pattern| match_path(&pattern, fact.text("target")))
            && (place.is_empty() || self.selects(&place, fact.text("to_context"), fact.text("to_layer")))
    }

    /// コンテキストの分からない場所は、どの選び方にも当たらない。
    fn selects(&self, selector: &Selector, context: &str, layer: &str) -> bool {
        !context.is_empty()
            && selector.iter().all(|(key, wanted)| match key.as_str() {
                "context" => context == wanted,
                "role" => self.0.get(context).copied().unwrap_or("") == wanted,
                "layer" => layer == wanted,
                // 使えない項目は SPEC-SCHEMA が指摘する
                _ => false,
            })
    }
}
