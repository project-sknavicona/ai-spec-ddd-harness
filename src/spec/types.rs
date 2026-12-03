//! spec/ の各ファイルの型。
//!
//! 項目の印の意味：
//!   - `required`  必須の項目（無ければ SPEC-SCHEMA）
//!   - `rationale` 理由の項目（無ければ SPEC-RATIONALE）
//!   - `optional`  印なし

use std::collections::BTreeMap;

use super::schema::{Req, Schema, Walker};
use crate::yaml::{FromNode, Node, TypeError};

/// 仕様の型を定め、読み込み（FromNode）と形の検査（Schema）を付ける。
macro_rules! spec_struct {
    ($(#[$m:meta])* $name:ident ($kind:expr) { $($f:ident : $t:ty = $key:literal $req:ident),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct $name { $(pub $f: $t),* }

        impl FromNode for $name {
            fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
                if n.kind != crate::yaml::Kind::Map {
                    if !n.is_null() {
                        errs.push(TypeError {
                            line: n.line,
                            message: format!("line {}: cannot unmarshal {} into spec.{}", n.line, super::schema::tag_of(n), stringify!($name)),
                        });
                    }
                    return Self::default();
                }
                $name { $($f: crate::yaml::field(n, $key, errs)),* }
            }
        }

        impl Schema for $name {
            fn walk(n: &Node, path: &str, w: &mut Walker) {
                if !w.alias(n, path) || n.kind != crate::yaml::Kind::Map {
                    return;
                }
                const FIELDS: &[(&str, Req)] = &[$(($key, spec_struct!(@req $req))),*];
                w.walk_struct(n, path, FIELDS, $kind, &|key: &str, v: &Node, p: &str, w: &mut Walker| {
                    match key {
                        $($key => <$t as Schema>::walk(v, p, w),)*
                        _ => {}
                    }
                });
            }
        }
    };
    (@req required) => { Req::Required };
    (@req rationale) => { Req::Rationale };
    (@req optional) => { Req::None };
}

spec_struct!(
    /// spec/harness.yaml（sdh コマンドの設定）。
    Harness("harness") {
        format: String = "format" required,
        min_tool_version: String = "min_tool_version" optional,
        exclude: Vec<String> = "exclude" optional,
    }
);

spec_struct!(
    /// spec/field.yaml（視野）。
    Field("field") {
        format: String = "format" required,
        contexts: Vec<String> = "contexts" required,
        laws: Vec<String> = "laws" optional,
        flows: Vec<String> = "flows" optional,
        code: Option<FieldCode> = "code" optional,
        out_of_field: Vec<OutOfField> = "out_of_field" optional,
        search: Option<FlowSearch> = "search" optional,
    }
);

spec_struct!(FieldCode("fieldcode") {
    include: Vec<String> = "include" optional,
    exclude: Vec<String> = "exclude" optional,
    readers: Vec<Reader> = "readers" optional,
    contexts: Vec<CodeContext> = "contexts" optional,
    names: Vec<NamingRule> = "names" optional,
});

spec_struct!(Reader("reader") {
    lang: String = "lang" required,
    by: String = "by" required,
    encoding: String = "encoding" optional,
    tsconfig: String = "tsconfig" optional,
    format: String = "format" optional,
    copybook_paths: Vec<String> = "copybook_paths" optional,
    extensions: Vec<String> = "extensions" optional,
});

spec_struct!(CodeContext("codecontext") {
    r#match: String = "match" required,
    context: String = "context" required,
    layer: String = "layer" required,
});

spec_struct!(NamingRule("namingrule") {
    lang: String = "lang" required,
    aggregate: String = "aggregate" optional,
    value_object: String = "value_object" optional,
    program: String = "program" optional,
});

spec_struct!(OutOfField("outoffield") {
    item: String = "item" required,
    reason: String = "reason" required,
});

spec_struct!(
    /// spec/strategic/context-map.yaml。
    ContextMap("contextmap") {
        format: String = "format" required,
        contexts: Vec<Context> = "contexts" required,
        relations: Vec<Relation> = "relations" optional,
    }
);

spec_struct!(Context("context") {
    name: String = "name" required,
    title: String = "title" optional,
    status: String = "status" optional,
    role: String = "role" optional,
    layers: Vec<String> = "layers" optional,
});

spec_struct!(Relation("relation") {
    id: String = "id" required,
    upstream: String = "upstream" required,
    downstream: String = "downstream" required,
    pattern: String = "pattern" required,
    carries: Vec<String> = "carries" optional,
    translations: Vec<Translation> = "translations" optional,
    status: String = "status" optional,
});

spec_struct!(Translation("translation") {
    id: String = "id" required,
    value: String = "value" required,
    source: String = "source" required,
    from: BTreeMap<String, String> = "from" required,
    to: BTreeMap<String, String> = "to" required,
    rationale: String = "rationale" rationale,
    basis: Vec<Basis> = "basis" optional,
});

spec_struct!(
    /// 根拠：理由（rationale）の拠りどころになる、仕様の外の文書（法令・契約・規格・内部の規則）。
    /// 要求・不変条件・方針・変換に、任意で書く。`sdh impact --basis` が参照先から逆に引く。
    Basis("basis") {
        kind: String = "kind" required,
        r#ref: String = "ref" required,
    }
);

spec_struct!(
    /// spec/strategic/glossary.yaml。
    Glossary("glossary") {
        format: String = "format" required,
        terms: Vec<Term> = "terms" optional,
    }
);

spec_struct!(Term("term") {
    term: String = "term" required,
    code_name: String = "code_name" optional,
    meanings: Vec<Meaning> = "meanings" optional,
});

spec_struct!(Meaning("meaning") {
    context: String = "context" required,
    definition: String = "definition" required,
});

spec_struct!(
    /// spec/contexts/<ctx>/model.yaml。
    Model("model") {
        format: String = "format" required,
        context: String = "context" required,
        value_objects: Vec<ValueObject> = "value_objects" optional,
        aggregates: Vec<Aggregate> = "aggregates" optional,
        events: Vec<Event> = "events" optional,
        policies: Vec<Policy> = "policies" optional,
    }
);

spec_struct!(ValueObject("value_object") {
    name: String = "name" required,
    convention: BTreeMap<String, String> = "convention" optional,
});

spec_struct!(Aggregate("aggregate") {
    name: String = "name" required,
    root: String = "root" optional,
    states: Vec<String> = "states" optional,
    invariants: Vec<Invariant> = "invariants" optional,
    commands: Vec<Command> = "commands" optional,
});

spec_struct!(Invariant("invariant") {
    id: String = "id" required,
    statement: String = "statement" required,
    rationale: String = "rationale" rationale,
    basis: Vec<Basis> = "basis" optional,
});

spec_struct!(Command("command") {
    name: String = "name" required,
    emits: Vec<String> = "emits" optional,
});

spec_struct!(Event("event") {
    name: String = "name" required,
    version: i32 = "version" optional,
    published: bool = "published" optional,
    fields: Vec<EventField> = "fields" optional,
});

spec_struct!(EventField("eventfield") {
    name: String = "name" required,
    r#type: String = "type" required,
});

spec_struct!(Policy("policy") {
    id: String = "id" required,
    name: String = "name" required,
    statement: String = "statement" required,
    order: Option<PolicyOrder> = "order" optional,
    rationale: String = "rationale" rationale,
    basis: Vec<Basis> = "basis" optional,
});

spec_struct!(PolicyOrder("policyorder") {
    before: Vec<String> = "before" optional,
    after: Vec<String> = "after" optional,
});

spec_struct!(
    /// spec/flows/FLOW-*.yaml。
    Flow("flow") {
        format: String = "format" required,
        id: String = "id" required,
        title: String = "title" required,
        status: String = "status" optional,
        carries: String = "carries" required,
        steps: Vec<FlowStep> = "steps" required,
        end_to_end: Vec<EndToEnd> = "end_to_end" optional,
        search: Option<FlowSearch> = "search" optional,
    }
);

spec_struct!(FlowStep("flowstep") {
    context: String = "context" required,
    produces: String = "produces" optional,
    via: String = "via" optional,
});

spec_struct!(EndToEnd("endtoend") {
    id: String = "id" required,
    statement: String = "statement" required,
    tolerance: f64 = "tolerance" optional,
    rationale: String = "rationale" rationale,
});

spec_struct!(
    /// 反例の探索の範囲を、流れごとに変えるときに書く（03）。
    FlowSearch("flowsearch") {
        seed: i64 = "seed" optional,
        min_lines: i32 = "min_lines" optional,
        max_lines: i32 = "max_lines" optional,
        min_value: f64 = "min_value" optional,
        max_value: f64 = "max_value" optional,
        trials: i32 = "trials" optional,
    }
);

spec_struct!(
    /// spec/features/FEAT-*.yaml。
    Feature("feature") {
        format: String = "format" required,
        id: String = "id" required,
        title: String = "title" required,
        status: String = "status" optional,
        requirements: Vec<Requirement> = "requirements" required,
        acceptance: Vec<Acceptance> = "acceptance" required,
    }
);

spec_struct!(Requirement("requirement") {
    id: String = "id" required,
    ears: String = "ears" required,
    rationale: String = "rationale" rationale,
    basis: Vec<Basis> = "basis" optional,
    touches: Option<Touches> = "touches" optional,
});

spec_struct!(Touches("touches") {
    context: String = "context" optional,
    elements: Vec<String> = "elements" optional,
    flows: Vec<String> = "flows" optional,
});

spec_struct!(Acceptance("acceptance") {
    id: String = "id" required,
    requirement: String = "requirement" required,
    given: String = "given" required,
    when: String = "when" required,
    then: String = "then" required,
});

spec_struct!(
    /// spec/laws.yaml（案件だけの法則）。
    Laws("laws") {
        format: String = "format" required,
        laws: Vec<ProjectLaw> = "laws" optional,
    }
);

spec_struct!(ProjectLaw("projectlaw") {
    id: String = "id" required,
    title: String = "title" required,
    forbid: Option<LawForbid> = "forbid" required,
    rationale: String = "rationale" rationale,
    question: String = "question" optional,
});

spec_struct!(LawForbid("lawforbid") {
    kind: String = "kind" required,
    subject: BTreeMap<String, String> = "subject" required,
    predicate: String = "predicate" required,
    object: BTreeMap<String, String> = "object" optional,
});

spec_struct!(
    /// spec/polestars.yaml（北極星）。
    Polestars("polestars") {
        format: String = "format" required,
        polestars: Vec<Polestar> = "polestars" optional,
    }
);

spec_struct!(Polestar("polestar") {
    pattern: String = "pattern" required,
    path: String = "path" required,
});

spec_struct!(
    /// spec/changes/CHG-*.yaml（変更要求）。
    Change("change") {
        format: String = "format" required,
        id: String = "id" required,
        title: String = "title" required,
        sources: Vec<String> = "sources" required,
        kind: String = "kind" required,
        affects: Vec<String> = "affects" required,
        rationale: String = "rationale" rationale,
    }
);

spec_struct!(
    /// spec/observations/OBS-*.yaml（観測記録）。
    Observation("observation") {
        format: String = "format" required,
        id: String = "id" required,
        title: String = "title" required,
        source: String = "source" required,
        relates_to: Vec<String> = "relates_to" optional,
        note: String = "note" optional,
    }
);
