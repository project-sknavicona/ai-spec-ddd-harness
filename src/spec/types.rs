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
        review: Option<Review> = "review" optional,
    }
);

spec_struct!(
    /// harness.yaml の review（人の確認の決まり）。
    Review("review") {
        solo: Option<Solo> = "solo" optional,
        rework: Option<Rework> = "rework" optional,
    }
);

spec_struct!(
    /// harness.yaml の review.rework（工程を一から見直すことを、人に提案する目安）。
    /// 目安を超えても、提案するだけで、見直すかどうかは人が決める。書かなければ既定の値を使う。0 はその目安を使わない。
    /// 割合（*_percent）は、プロジェクトの規模に応じるよう、総数に対する百分率で書く。
    Rework("rework") {
        rounds: Option<i64> = "rounds" optional,
        max_stages: Option<i64> = "max_stages" optional,
        diff_percent: Option<i64> = "diff_percent" optional,
        root_percent: Option<i64> = "root_percent" optional,
        feature_percent: Option<i64> = "feature_percent" optional,
    }
);

spec_struct!(
    /// harness.yaml の review.solo（一人で通してよい条件）。
    /// 条件をすべて満たす工程成果物は、承認（書いた人以外）の代わりに、審査（書いた本人でもよい）で確かめられる。
    /// 確かめ方は、工程成果物の中身から決める（誰が書いたかでは決めない）。
    Solo("solo") {
        stages: Vec<String> = "stages" required,
        trusted: Vec<String> = "trusted" required,
        always_approve: Vec<String> = "always_approve" optional,
        max_contexts: Option<i64> = "max_contexts" optional,
        max_corrections: Option<i64> = "max_corrections" optional,
        max_rounds: Option<i64> = "max_rounds" optional,
    }
);

spec_struct!(
    /// spec/field.yaml（検査範囲）。
    Field("field") {
        format: String = "format" required,
        contexts: Vec<String> = "contexts" required,
        laws: Vec<String> = "laws" optional,
        flows: Vec<String> = "flows" optional,
        code: Option<FieldCode> = "code" optional,
        out_of_field: Vec<OutOfField> = "out_of_field" optional,
        external_contracts: Option<Vec<ExternalContract>> = "external_contracts" optional,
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
    /// 使っている外部の公開契約（field.yaml の external_contracts）。相手の仕様書のコピーを置いて照合するものは、
    /// context-map.yaml の external に書く。ここには、コピーを置かないもの（クラウドの API・OS の機能など）を書く。
    /// 空の一覧（[]）は、使っているものが無いという明記。
    ExternalContract("externalcontract") {
        name: String = "name" required,
        kind: String = "kind" required,
        provider: String = "provider" required,
        version: String = "version" optional,
        contexts: Vec<String> = "contexts" optional,
        items: Vec<ContractItem> = "items" required,
        check: String = "check" optional,
        document: String = "document" optional,
    }
);

spec_struct!(
    /// 外部に公開しているもの（context-map.yaml の public_contracts）。変えると、外の人やプログラムが困るもの。
    /// 誰が使っているかは、公開する側からは把握できないので書かない。依存は、使う側（要求の touches.contracts と、
    /// external_contracts の contexts）に書く。
    /// 空の一覧（[]）は、公開しているものが無いという明記。
    PublicContract("publiccontract") {
        name: String = "name" required,
        kind: String = "kind" required,
        contexts: Vec<String> = "contexts" optional,
        items: Vec<PublicItem> = "items" required,
        document: String = "document" optional,
    }
);

spec_struct!(
    /// 公開しているもの 1 つ。data は、やり取りするデータの型と内容。change_risk は、data から想定した、変えたときに
    /// 使う側で起きること。使う側を把握できなくても、型と内容から想定できるので、項目ごとに書く。
    PublicItem("publicitem") {
        name: String = "name" required,
        description: String = "description" required,
        data: String = "data" required,
        change_risk: String = "change_risk" required,
    }
);

spec_struct!(ContractItem("contractitem") {
    name: String = "name" required,
    description: String = "description" required,
});

spec_struct!(
    /// spec/strategic/context-map.yaml。
    ContextMap("contextmap") {
        format: String = "format" required,
        name: String = "name" optional,
        purpose: String = "purpose" optional,
        background: String = "background" optional,
        contexts: Vec<Context> = "contexts" required,
        relations: Vec<Relation> = "relations" optional,
        public_contracts: Option<Vec<PublicContract>> = "public_contracts" optional,
    }
);

spec_struct!(Context("context") {
    name: String = "name" required,
    title: String = "title" optional,
    status: String = "status" optional,
    role: String = "role" optional,
    layers: Vec<String> = "layers" optional,
    external: Option<External> = "external" optional,
});

spec_struct!(
    /// 外部のシステム（検査範囲の外にあり、ソースを観測できない相手）との約束。
    /// 相手の仕様書の写し（snapshot）をリポジトリに置き、仕様が前提にする版と写しのハッシュ値（digest）を固定する。
    /// 写しが変わったのに仕様が追従していなければ、EXTERNAL-SNAPSHOT が指摘する。
    External("external") {
        provider: String = "provider" required,
        version: String = "version" required,
        snapshot: String = "snapshot" required,
        digest: String = "digest" required,
        source: String = "source" optional,
        uses: Vec<ExternalUse> = "uses" optional,
    }
);

spec_struct!(
    /// 外部のシステムの、使っている操作・イベント。項目は、相手の仕様書の写しから、使うものだけを書く。
    /// type は、翻訳する層（腐敗防止層）で、この操作・イベントの項目を受け渡すコードの型の名前。
    /// 書けば、EXTERNAL-ACL-FIELDS が、その型の項目と fields を照合する。
    /// version は、写しが ほかの案件の model.yaml のとき、前提にするイベントの版。EXTERNAL-PUBLISHED が照合する。
    ExternalUse("externaluse") {
        name: String = "name" required,
        r#type: String = "type" optional,
        version: Option<i64> = "version" optional,
        fields: Vec<EventField> = "fields" optional,
    }
);

spec_struct!(Relation("relation") {
    id: String = "id" required,
    upstream: String = "upstream" required,
    downstream: String = "downstream" required,
    pattern: String = "pattern" required,
    carries: Vec<String> = "carries" optional,
    translations: Vec<Translation> = "translations" optional,
    status: String = "status" optional,
    rationale: String = "rationale" optional,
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
    terminal: Vec<String> = "terminal" optional,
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
    from: Vec<String> = "from" optional,
    to: String = "to" optional,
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
        purpose: String = "purpose" optional,
        stories: Vec<String> = "stories" optional,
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
    contracts: Vec<String> = "contracts" optional,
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
    /// spec/polestars.yaml（手本コード）。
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
        cause: String = "cause" optional,
        affects: Vec<String> = "affects" required,
        rollback: String = "rollback" optional,
        rationale: String = "rationale" rationale,
        story: String = "story" optional,
    }
);

spec_struct!(
    /// spec/stories/STORY-*.yaml（ストーリー）。人が AI に相談した、作るものの出発点。
    /// 誰として（as）・何をしたい（want）・なぜなら（so_that）の 3 つを、人の言葉のまま書く。
    /// 進める中で人に聞いた問いと答え（人が求めているものをはっきりさせるための問いだけ）を questions に残す。
    Story("story") {
        format: String = "format" required,
        id: String = "id" required,
        title: String = "title" optional,
        who: String = "as" required,
        want: String = "want" required,
        so_that: String = "so_that" required,
        questions: Vec<StoryQuestion> = "questions" optional,
    }
);

spec_struct!(
    /// ストーリーについて、進める中で人に聞いた問いと答え。
    StoryQuestion("storyquestion") {
        stage: String = "stage" optional,
        q: String = "q" required,
        a: String = "a" optional,
    }
);

spec_struct!(
    /// spec/decisions/ADR-*.md の先頭の YAML（--- で囲む）。設計判断のうち、sdh コマンドが読む部分。
    /// relates_to に書いた法則・要素・コンテキストに関わる指摘と sdh contract に、選ばなかった案を添える。
    Decision("decision") {
        format: String = "format" required,
        id: String = "id" required,
        title: String = "title" required,
        relates_to: Vec<String> = "relates_to" optional,
        rejected: Vec<RejectedOption> = "rejected" optional,
    }
);

spec_struct!(
    /// 選ばなかった案と、その理由。
    RejectedOption("rejected") {
        option: String = "option" required,
        reason: String = "reason" required,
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
        measurements: Vec<Measurement> = "measurements" optional,
        note: String = "note" optional,
    }
);

spec_struct!(
    /// 観測記録の、測った値。target は目標（品質の目標か運用の項目）の ID。
    Measurement("measurement") {
        target: String = "target" required,
        value: f64 = "value" required,
    }
);

spec_struct!(
    /// spec/strategic/quality.yaml（品質の目標）。
    Quality("quality") {
        format: String = "format" required,
        goals: Vec<Target> = "goals" optional,
    }
);

spec_struct!(
    /// spec/operations.yaml（運用の項目）。
    Operations("operations") {
        format: String = "format" required,
        items: Vec<Target> = "items" optional,
    }
);

spec_struct!(
    /// 目標：品質の目標（QLT-）と運用の項目（OPS-）。形は同じで、観測記録の測った値が target で指す。
    Target("target") {
        id: String = "id" required,
        statement: String = "statement" required,
        status: String = "status" optional,
        measured_by: String = "measured_by" optional,
        unit: String = "unit" optional,
        threshold: Option<Threshold> = "threshold" optional,
        relates_to: Vec<String> = "relates_to" optional,
        rationale: String = "rationale" optional,
    }
);

spec_struct!(
    /// しきい値：守る範囲。値が min より小さいか、max より大きいと、外れたとみなす。
    Threshold("threshold") {
        min: Option<f64> = "min" optional,
        max: Option<f64> = "max" optional,
    }
);

impl Threshold {
    /// 値が範囲から外れた大きさ（外れていなければ 0）。
    /// 浮動小数点の誤差（2.8 − 2 が 0.7999… になる）が結果に出ないよう、小数第 9 位に丸める。
    pub fn excess(&self, value: f64) -> f64 {
        let round = |x: f64| (x * 1e9).round() / 1e9;
        if let Some(max) = self.max
            && value > max
        {
            return round(value - max);
        }
        if let Some(min) = self.min
            && value < min
        {
            return round(min - value);
        }
        0.0
    }

    /// 人が読む書き方（例：2 以下、99.9 以上、1〜5）。単位を後ろに付ける。
    pub fn text(&self, unit: &str) -> String {
        match (self.min, self.max) {
            (Some(a), Some(b)) => format!("{a}〜{}", with_unit(b, unit)),
            (Some(a), None) => format!("{}以上", with_unit(a, unit)),
            (None, Some(b)) => format!("{}以下", with_unit(b, unit)),
            (None, None) => String::new(),
        }
    }
}

/// 値に単位を付ける（2.8 秒、99.5%）。英数字や記号の単位は、間を空けない。
pub fn with_unit(value: f64, unit: &str) -> String {
    if unit.is_empty() || unit.is_ascii() { format!("{value}{unit}") } else { format!("{value} {unit}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_excess_and_text() {
        let max = Threshold { min: None, max: Some(2.0) };
        assert_eq!(max.excess(2.0), 0.0);
        assert_eq!(max.excess(2.5), 0.5);
        assert_eq!(max.text("秒"), "2 秒以下");
        let min = Threshold { min: Some(99.9), max: None };
        assert_eq!(min.excess(99.9), 0.0);
        assert_eq!(min.excess(99.5), 0.4);
        assert_eq!(max.excess(2.8), 0.8);
        assert_eq!(min.text("%"), "99.9%以上");
        let range = Threshold { min: Some(1.0), max: Some(5.0) };
        assert_eq!((range.excess(0.0), range.excess(3.0), range.excess(7.0)), (1.0, 0.0, 2.0));
        assert_eq!(range.text(""), "1〜5");
    }
}
