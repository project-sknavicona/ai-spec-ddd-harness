//! ファイルごとの約束（sdh contract。04 の「ファイルごとの約束」）。
//!
//! コードのファイルを書く前に、そのファイルが守る約束を、仕様だけから集めて出す：
//! 属するコンテキストと層、依存してよい先、案件の法則、集約・値オブジェクト・不変条件・方針、
//! 関係の変換、通る流れと通しの約束、触れる受入基準、手本コード、設計判断（選ばなかった案）。
//! 判定はしない（判定は sdh check）。書く前に知らせて、違反を書いてから直す往復を減らすためのもの。
//! コードは読まないので、仕様が同じなら同じ結果になり、フックから呼んでも速い。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::decision;
use crate::gojson::Value;
use crate::report::DecisionRef;
use crate::spec::{FieldCode, Spec};
use crate::telescope::{any_match, match_path};

/// 1 つのファイルの約束。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contract {
    /// 根からの相対パス（/ 区切り）
    pub file: String,
    /// 検査範囲（field.yaml の code の include・exclude）に入るか
    pub in_field: bool,
    /// 属するコンテキストと層（code.contexts の最初に当てはまったもの）。無ければ空。
    pub context: String,
    pub layer: String,
    pub context_title: String,
    pub role: String,
    /// コンテキストの層の並び
    pub layers: Vec<String>,
    /// 依存してよい上流（このコンテキストが下流の関係）
    pub upstream: Vec<Link>,
    /// このコンテキストに依存してよい下流（このコンテキストが上流の関係）
    pub downstream: Vec<Link>,
    pub laws: Vec<LawLine>,
    pub aggregates: Vec<Aggregate>,
    pub value_objects: Vec<ValueObject>,
    pub events: Vec<String>,
    pub policies: Vec<Item>,
    pub translations: Vec<Translation>,
    pub flows: Vec<FlowLine>,
    pub requirements: Vec<Requirement>,
    pub polestars: Vec<Item>,
    pub decisions: Vec<DecisionRef>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Link {
    pub context: String,
    pub relation: String,
    pub pattern: String,
    pub carries: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LawLine {
    pub id: String,
    pub title: String,
    /// 禁じること（人が読む形）
    pub forbid: String,
    pub rationale: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aggregate {
    pub name: String,
    pub states: Vec<String>,
    pub invariants: Vec<Item>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValueObject {
    pub name: String,
    pub convention: BTreeMap<String, String>,
}

/// ID と文の組（不変条件・方針・手本コードなど）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Translation {
    pub id: String,
    pub relation: String,
    pub value: String,
    pub from: BTreeMap<String, String>,
    pub to: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowLine {
    pub id: String,
    pub title: String,
    pub carries: String,
    pub end_to_end: Vec<Item>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Requirement {
    pub feature: String,
    pub feature_title: String,
    pub id: String,
    pub ears: String,
    /// 受入基準の ID と then
    pub acceptance: Vec<Item>,
}

/// 検査範囲に入るか（include に当てはまり、exclude に当てはまらない）。
pub fn in_field(code: &FieldCode, rel: &str) -> bool {
    any_match(&code.include, rel) && !any_match(&code.exclude, rel)
}

/// ファイルの約束を、仕様から集める。
pub fn build(s: &Spec, rel: &str) -> Contract {
    let mut c = Contract { file: rel.to_string(), ..Default::default() };
    let Some(code) = s.field.as_ref().and_then(|f| f.value.code.as_ref()) else { return c };
    c.in_field = in_field(code, rel);
    let Some(cc) = code.contexts.iter().find(|x| match_path(&x.r#match, rel)) else { return c };
    let ctx = cc.context.clone();
    c.context = ctx.clone();
    c.layer = cc.layer.clone();

    if let Some(cm) = &s.context_map {
        if let Some(x) = cm.value.contexts.iter().find(|x| x.name == ctx) {
            c.context_title = x.title.clone();
            c.role = x.role.clone();
            c.layers = x.layers.clone();
        }
        for r in &cm.value.relations {
            if r.status == "deprecated" {
                continue;
            }
            let link = |other: &str| Link { context: other.into(), relation: r.id.clone(), pattern: r.pattern.clone(), carries: r.carries.clone() };
            if r.downstream == ctx && r.upstream != ctx {
                c.upstream.push(link(&r.upstream));
            }
            if r.upstream == ctx && r.downstream != ctx {
                c.downstream.push(link(&r.downstream));
            }
            if r.downstream == ctx || r.upstream == ctx {
                for t in &r.translations {
                    c.translations.push(Translation { id: t.id.clone(), relation: r.id.clone(), value: t.value.clone(), from: t.from.clone(), to: t.to.clone() });
                }
            }
        }
    }

    // 案件の法則：主語の側（このファイルが違反しうる）に当てはまるもの
    let role_of = |name: &str| -> String {
        s.context_map.as_ref().and_then(|cm| cm.value.contexts.iter().find(|x| x.name == name)).map(|x| x.role.clone()).unwrap_or_default()
    };
    if let Some(laws) = &s.laws {
        for l in &laws.value.laws {
            let Some(fb) = &l.forbid else { continue };
            let selects = fb.subject.iter().all(|(k, v)| match k.as_str() {
                "context" => *v == ctx,
                "role" => role_of(&ctx) == *v,
                "layer" => *v == c.layer,
                _ => false,
            });
            if !selects {
                continue;
            }
            let mut forbid = format!("{} {}", fb.kind, fb.predicate);
            if !fb.object.is_empty() {
                let obj: Vec<String> = fb.object.iter().map(|(k, v)| format!("{k}={v}")).collect();
                forbid.push_str(&format!(" → {}", obj.join("・")));
            }
            c.laws.push(LawLine { id: l.id.clone(), title: l.title.clone(), forbid, rationale: l.rationale.clone() });
        }
    }

    if let Some(m) = s.models.iter().find(|m| m.value.context == ctx) {
        for a in &m.value.aggregates {
            c.aggregates.push(Aggregate {
                name: a.name.clone(),
                states: a.states.clone(),
                invariants: a.invariants.iter().map(|i| Item { id: i.id.clone(), text: i.statement.clone() }).collect(),
            });
        }
        for v in &m.value.value_objects {
            c.value_objects.push(ValueObject { name: v.name.clone(), convention: v.convention.clone() });
        }
        for e in &m.value.events {
            let mut t = e.name.clone();
            if e.published {
                t.push_str(&format!("（公開・バージョン {}）", e.version));
            }
            c.events.push(t);
        }
        for p in &m.value.policies {
            c.policies.push(Item { id: p.id.clone(), text: format!("{}：{}", p.name, p.statement) });
        }
    }

    for fl in &s.flows {
        if fl.value.status == "deprecated" || !fl.value.steps.iter().any(|st| st.context == ctx) {
            continue;
        }
        c.flows.push(FlowLine {
            id: fl.value.id.clone(),
            title: fl.value.title.clone(),
            carries: fl.value.carries.clone(),
            end_to_end: fl.value.end_to_end.iter().map(|e| Item { id: e.id.clone(), text: e.statement.clone() }).collect(),
        });
    }

    let own = own_elements(s, &ctx);
    for f in &s.features {
        if f.value.status == "deprecated" {
            continue;
        }
        for r in &f.value.requirements {
            let Some(t) = &r.touches else { continue };
            if t.context != ctx && !t.elements.iter().any(|e| own.contains(e)) {
                continue;
            }
            c.requirements.push(Requirement {
                feature: f.value.id.clone(),
                feature_title: f.value.title.clone(),
                id: r.id.clone(),
                ears: r.ears.clone(),
                acceptance: f.value.acceptance.iter().filter(|a| a.requirement == r.id).map(|a| Item { id: a.id.clone(), text: a.then.clone() }).collect(),
            });
        }
    }

    if let Some(ps) = &s.polestars {
        for p in &ps.value.polestars {
            if let Some(pc) = code.contexts.iter().find(|x| match_path(&x.r#match, &p.path))
                && pc.context == ctx
                && pc.layer == c.layer
            {
                c.polestars.push(Item { id: p.pattern.clone(), text: p.path.clone() });
            }
        }
    }

    // 設計判断：このファイルに当てはまる法則と、このコンテキストの要素に関わるもの
    let mut laws: BTreeSet<String> = ["LAYER-DIRECTION", "CONTEXT-BOUNDARY", "CARRIES-TYPE", "MODEL-CODE-NAME", "AC-TEST", "POLESTAR-CLEAN"].iter().map(|x| x.to_string()).collect();
    laws.extend(c.laws.iter().map(|l| l.id.clone()));
    let mut elements = own;
    elements.extend(c.requirements.iter().flat_map(|r| {
        let mut v = vec![r.feature.clone(), r.id.clone()];
        v.extend(r.acceptance.iter().map(|a| a.id.clone()));
        v
    }));
    c.decisions = s.decisions.iter().filter(|d| decision::relates(s, &d.value, &laws, &elements)).map(|d| decision::to_ref(s, d)).collect();
    c
}

/// コンテキストに属する要素の ID・名前（コンテキストの名前を含む）。
fn own_elements(s: &Spec, ctx: &str) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = [ctx.to_string()].into_iter().collect();
    if let Some(m) = s.models.iter().find(|m| m.value.context == ctx) {
        for a in &m.value.aggregates {
            out.insert(a.name.clone());
            out.extend(a.invariants.iter().map(|i| i.id.clone()));
            out.extend(a.commands.iter().map(|c| c.name.clone()));
        }
        out.extend(m.value.value_objects.iter().map(|v| v.name.clone()));
        out.extend(m.value.events.iter().map(|e| e.name.clone()));
        out.extend(m.value.policies.iter().map(|p| p.id.clone()));
    }
    if let Some(cm) = &s.context_map {
        for r in &cm.value.relations {
            if r.upstream == ctx || r.downstream == ctx {
                out.insert(r.id.clone());
                out.extend(r.translations.iter().map(|t| t.id.clone()));
            }
        }
    }
    for fl in &s.flows {
        if fl.value.steps.iter().any(|st| st.context == ctx) {
            out.insert(fl.value.id.clone());
            out.extend(fl.value.end_to_end.iter().map(|e| e.id.clone()));
        }
    }
    out
}

fn conv(m: &BTreeMap<String, String>) -> String {
    m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("・")
}

fn links(xs: &[Link]) -> String {
    xs.iter()
        .map(|l| {
            let carries = if l.carries.is_empty() { String::new() } else { format!("。運ぶ値 {}", l.carries.join("・")) };
            format!("{}（{}、{}{}）", l.context, l.relation, l.pattern, carries)
        })
        .collect::<Vec<_>>()
        .join("、")
}

/// 人と AI が読む形。
pub fn to_text(c: &Contract) -> String {
    let mut b = String::new();
    if c.context.is_empty() {
        if c.in_field {
            let _ = writeln!(b, "{}：検査範囲のコードですが、field.yaml の code.contexts のどれにも当てはまりません（コンテキストと層が決まらないので、法則で判定されません）", c.file);
        } else {
            let _ = writeln!(b, "{}：検査範囲（field.yaml の code）の外です。sdh の法則では判定されません", c.file);
        }
        return b;
    }
    let title = if c.context_title.is_empty() { String::new() } else { format!("（{}）", c.context_title) };
    let role = if c.role.is_empty() { String::new() } else { format!("・役割 {}", c.role) };
    let _ = writeln!(b, "{}：コンテキスト {}{}・層 {}{}", c.file, c.context, title, c.layer, role);
    if !c.in_field {
        let _ = writeln!(b, "  （注意：検査範囲の include・exclude の外なので、sdh check はこのファイルを読みません）");
    }

    let _ = writeln!(b, "\n依存してよい先：");
    let _ = writeln!(b, "  - 同じコンテキスト {} の中", c.context);
    if c.upstream.is_empty() {
        let _ = writeln!(b, "  - ほかのコンテキストへの依存は、関係が宣言されていないので不可 [CONTEXT-BOUNDARY]");
    } else {
        let _ = writeln!(b, "  - 上流のコンテキスト：{}。これ以外のコンテキストには依存しない [CONTEXT-BOUNDARY]", links(&c.upstream));
        let _ = writeln!(b, "  - 上流のコンテキストのドメイン層の型は、その関係の運ぶ値にあるものだけを使う [CARRIES-TYPE]");
    }
    if !c.downstream.is_empty() {
        let _ = writeln!(b, "  - 下流（このコンテキストに依存してよい側）：{}。下流には依存しない", links(&c.downstream));
    }
    if c.layer == "domain" {
        let others: Vec<&String> = c.layers.iter().filter(|l| *l != "domain").collect();
        let others = if others.is_empty() { "ほかの層".to_string() } else { others.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("・") };
        let _ = writeln!(b, "  - ドメイン層なので、同じコンテキストでも {others} に依存しない。外の機能が要るなら、ドメイン層にインターフェースを置く [LAYER-DIRECTION]");
    } else {
        let _ = writeln!(b, "  - {} 層のコードに、ドメイン層から依存させない [LAYER-DIRECTION]", c.layer);
    }

    if !c.laws.is_empty() {
        let _ = writeln!(b, "\n案件の法則（このファイルに当てはまるもの）：");
        for l in &c.laws {
            let _ = writeln!(b, "  - {}「{}」：{} を禁じる。理由：{}", l.id, l.title, l.forbid, l.rationale);
        }
    }

    if !c.aggregates.is_empty() || !c.value_objects.is_empty() {
        let _ = writeln!(b, "\n集約・値オブジェクト（同じ名前の型を、このコンテキストのコードに置く [MODEL-CODE-NAME]）：");
        for a in &c.aggregates {
            let states = if a.states.is_empty() { String::new() } else { format!("（状態：{}）", a.states.join("→")) };
            let _ = writeln!(b, "  - 集約 {}{}", a.name, states);
            for i in &a.invariants {
                let _ = writeln!(b, "    - 不変条件 {}：{}", i.id, i.text);
            }
        }
        for v in &c.value_objects {
            let cv = if v.convention.is_empty() { String::new() } else { format!("（規約：{}）", conv(&v.convention)) };
            let _ = writeln!(b, "  - 値オブジェクト {}{}", v.name, cv);
        }
    }
    if !c.events.is_empty() {
        let _ = writeln!(b, "\nイベント：{}", c.events.join("、"));
    }
    if !c.policies.is_empty() {
        let _ = writeln!(b, "\n方針：");
        for p in &c.policies {
            let _ = writeln!(b, "  - {} {}", p.id, p.text);
        }
    }
    if !c.translations.is_empty() {
        let _ = writeln!(b, "\n関係の変換（境界で値の規約を変える場所。これ以外の場所で規約を変えない）：");
        for t in &c.translations {
            let _ = writeln!(b, "  - {}（{}）{}：{} → {}", t.id, t.relation, t.value, conv(&t.from), conv(&t.to));
        }
    }
    if !c.flows.is_empty() {
        let _ = writeln!(b, "\nこのコンテキストを含む流れ：");
        for f in &c.flows {
            let _ = writeln!(b, "  - {} {}（運ぶ値 {}）", f.id, f.title, f.carries);
            for e in &f.end_to_end {
                let _ = writeln!(b, "    - 通しの約束 {}：{}", e.id, e.text);
            }
        }
    }
    if !c.requirements.is_empty() {
        let _ = writeln!(b, "\n触れる要求と受入基準（テストの名前か直前のコメントに受入基準の ID を書く [AC-TEST]）：");
        for r in &c.requirements {
            let _ = writeln!(b, "  - {} {}：{} {}", r.feature, r.feature_title, r.id, r.ears);
            for a in &r.acceptance {
                let _ = writeln!(b, "    - {}：{}", a.id, a.text);
            }
        }
    }
    if !c.polestars.is_empty() {
        let _ = writeln!(b, "\n手本コード（同じコンテキスト・層の手本）：");
        for p in &c.polestars {
            let _ = writeln!(b, "  - {}：{}", p.id, p.text);
        }
    }
    if !c.decisions.is_empty() {
        let _ = writeln!(b, "\n設計判断（選ばなかった案を、もう一度提案しない）：");
        for d in &c.decisions {
            let _ = writeln!(b, "  - {}", crate::report::decision_text(d));
        }
    }
    b
}

fn items(xs: &[Item]) -> Value {
    Value::Arr(xs.iter().map(|i| Value::Obj(vec![("id".into(), Value::str(&i.id)), ("text".into(), Value::str(&i.text))])).collect())
}

fn strmap(m: &BTreeMap<String, String>) -> Value {
    Value::Obj(m.iter().map(|(k, v)| (k.clone(), Value::str(v))).collect())
}

fn link_json(xs: &[Link]) -> Value {
    Value::Arr(
        xs.iter()
            .map(|l| {
                Value::Obj(vec![
                    ("context".into(), Value::str(&l.context)),
                    ("relation".into(), Value::str(&l.relation)),
                    ("pattern".into(), Value::str(&l.pattern)),
                    ("carries".into(), Value::strs(&l.carries)),
                ])
            })
            .collect(),
    )
}

/// JSON の形（AI が読む）。
pub fn to_json(c: &Contract) -> Value {
    Value::Obj(vec![
        ("file".into(), Value::str(&c.file)),
        ("in_field".into(), Value::Bool(c.in_field)),
        ("context".into(), Value::str(&c.context)),
        ("layer".into(), Value::str(&c.layer)),
        ("context_title".into(), Value::str(&c.context_title)),
        ("role".into(), Value::str(&c.role)),
        ("layers".into(), Value::strs(&c.layers)),
        ("upstream".into(), link_json(&c.upstream)),
        ("downstream".into(), link_json(&c.downstream)),
        (
            "laws".into(),
            Value::Arr(
                c.laws
                    .iter()
                    .map(|l| {
                        Value::Obj(vec![
                            ("id".into(), Value::str(&l.id)),
                            ("title".into(), Value::str(&l.title)),
                            ("forbid".into(), Value::str(&l.forbid)),
                            ("rationale".into(), Value::str(&l.rationale)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "aggregates".into(),
            Value::Arr(
                c.aggregates
                    .iter()
                    .map(|a| {
                        Value::Obj(vec![
                            ("name".into(), Value::str(&a.name)),
                            ("states".into(), Value::strs(&a.states)),
                            ("invariants".into(), items(&a.invariants)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "value_objects".into(),
            Value::Arr(
                c.value_objects.iter().map(|v| Value::Obj(vec![("name".into(), Value::str(&v.name)), ("convention".into(), strmap(&v.convention))])).collect(),
            ),
        ),
        ("events".into(), Value::strs(&c.events)),
        ("policies".into(), items(&c.policies)),
        (
            "translations".into(),
            Value::Arr(
                c.translations
                    .iter()
                    .map(|t| {
                        Value::Obj(vec![
                            ("id".into(), Value::str(&t.id)),
                            ("relation".into(), Value::str(&t.relation)),
                            ("value".into(), Value::str(&t.value)),
                            ("from".into(), strmap(&t.from)),
                            ("to".into(), strmap(&t.to)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "flows".into(),
            Value::Arr(
                c.flows
                    .iter()
                    .map(|f| {
                        Value::Obj(vec![
                            ("id".into(), Value::str(&f.id)),
                            ("title".into(), Value::str(&f.title)),
                            ("carries".into(), Value::str(&f.carries)),
                            ("end_to_end".into(), items(&f.end_to_end)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "requirements".into(),
            Value::Arr(
                c.requirements
                    .iter()
                    .map(|r| {
                        Value::Obj(vec![
                            ("feature".into(), Value::str(&r.feature)),
                            ("feature_title".into(), Value::str(&r.feature_title)),
                            ("id".into(), Value::str(&r.id)),
                            ("ears".into(), Value::str(&r.ears)),
                            ("acceptance".into(), items(&r.acceptance)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("polestars".into(), items(&c.polestars)),
        ("decisions".into(), Value::Arr(c.decisions.iter().map(crate::report::decision_json).collect())),
    ])
}

/// 文字数（char）の上限で切る。切ったら、続きの見方を書き足す。
pub fn truncate(text: &str, max_chars: usize, file: &str) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    if let Some(i) = out.rfind('\n') {
        out.truncate(i + 1);
    }
    out.push_str(&format!("…（長いので途中まで。全体は sdh contract {file}）\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn example() -> Spec {
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases/01-example-valid/input");
        crate::spec::load(&input).unwrap().0
    }

    #[test]
    fn collects_from_spec() {
        let s = example();
        let code = s.field.as_ref().unwrap().value.code.as_ref().unwrap();
        let cc = code.contexts.iter().find(|c| c.layer == "domain").expect("例に domain 層の対応がありません").clone();
        // match のパターンから、当てはまるファイルの名前を作る
        let file = cc.r#match.replace("**", "x").replace('*', "x") + if cc.r#match.ends_with("**") { "/a.go" } else { "" };
        let c = build(&s, &file);
        assert_eq!(c.context, cc.context, "{file}");
        assert_eq!(c.layer, "domain");
        let t = to_text(&c);
        assert!(t.contains("[LAYER-DIRECTION]") && t.contains("[CONTEXT-BOUNDARY]"), "{t}");
        assert_eq!(to_json(&c).get("context").and_then(Value::as_str), Some(cc.context.as_str()));
    }

    #[test]
    fn outside_field() {
        let s = example();
        let c = build(&s, "nowhere/x.txt");
        assert!(c.context.is_empty());
        assert!(to_text(&c).contains("外です") || to_text(&c).contains("当てはまりません"));
    }

    #[test]
    fn truncates_at_line() {
        let t = "あいう\nえお\nかきくけこ\n";
        assert_eq!(truncate(t, 100, "f"), t);
        let cut = truncate(t, 7, "f");
        assert!(cut.starts_with("あいう\nえお\n…") && cut.contains("sdh contract f"), "{cut}");
    }
}
