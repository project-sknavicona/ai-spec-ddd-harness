//! 通しのずれ・経路のずれの法則（03）。
//! 照合の段（FLOW-PAIR・FLOW-UNTRANSLATED・ROUTE-DECL）は規約を文字として比べ、すべての規約のキーを見る。
//! 計算の段（FLOW-THROUGH・ROUTE-CONSISTENT）は実際に計算して反例を探し、計算できる規約（金額の端数処理）だけを見る。

use std::collections::{BTreeMap, BTreeSet};

use super::{Input, Law, Result};
use crate::flow::{self, Conv};
use crate::report::{self, Finding, Unobserved};
use crate::spec::{Relation, Spec, Translation};

/// 流れの法則が置く仮定（03 の P6 の例）。
pub const ASSUME_FLOWS_COMPLETE: &str = "流れの宣言に漏れが無い";

/// 流れの法則が使う仕様の索引。
pub(super) struct World<'a> {
    pub s: &'a Spec,
    pub rels: BTreeMap<&'a str, &'a Relation>,
    pub rel_list: &'a [Relation],
    /// "ctx.VO" → 規約
    pub conv: BTreeMap<String, &'a Conv>,
    /// 主語 → 観測事実の ID
    pub fact_ids: BTreeMap<&'a str, Vec<&'a str>>,
}

impl<'a> World<'a> {
    pub fn new(input: &Input<'a>) -> World<'a> {
        let mut w = World {
            s: input.spec,
            rels: BTreeMap::new(),
            rel_list: &[],
            conv: BTreeMap::new(),
            fact_ids: BTreeMap::new(),
        };
        if let Some(cm) = &input.spec.context_map {
            w.rel_list = &cm.value.relations;
            for r in w.rel_list {
                w.rels.insert(&r.id, r);
            }
        }
        for m in &input.spec.models {
            for vo in &m.value.value_objects {
                if !vo.convention.is_empty() {
                    w.conv
                        .insert(format!("{}.{}", m.value.context, vo.name), &vo.convention);
                }
            }
        }
        for f in input.facts {
            w.fact_ids.entry(&f.subject).or_default().push(&f.id);
        }
        w
    }

    pub fn conv(&self, key: &str) -> Option<&'a Conv> {
        self.conv.get(key).copied()
    }

    pub fn pos(&self, id: &str) -> String {
        match self.s.id_pos.get(id) {
            Some(p) => p.to_string(),
            None => String::new(),
        }
    }

    pub fn vo_pos(&self, ctx: &str, vo: &str) -> String {
        for m in &self.s.models {
            if m.value.context == ctx {
                if let Some(p) = self
                    .s
                    .name_pos
                    .get(&format!("value_object:{vo}@{}", m.path))
                {
                    return p.to_string();
                }
                return m.path.clone();
            }
        }
        String::new()
    }

    /// 主語ごとの観測事実の ID を、重複を除いて並べて返す。
    pub fn facts<S: AsRef<str>>(&self, subjects: &[S]) -> Vec<String> {
        let mut set: BTreeSet<&str> = BTreeSet::new();
        for s in subjects {
            if let Some(ids) = self.fact_ids.get(s.as_ref()) {
                set.extend(ids.iter().copied());
            }
        }
        set.into_iter().map(String::from).collect()
    }
}

pub(super) fn traces<S: AsRef<str>>(ps: &[S]) -> Vec<String> {
    ps.iter()
        .map(|p| p.as_ref())
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// 関係の、値 v の変換を返す（最初のもの）。
pub(super) fn translation_for<'a>(r: &'a Relation, v: &str) -> Option<&'a Translation> {
    r.translations.iter().find(|t| t.value == v)
}

fn format_conv(keys: &[String], c: &Conv) -> String {
    keys.iter()
        .map(|k| format!("{}: {}", k, c.get(k).map(String::as_str).unwrap_or("")))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn append_once(xs: &mut Vec<String>, x: &str) {
    if !xs.iter().any(|s| s == x) {
        xs.push(x.to_string());
    }
}

// ---- FLOW-PAIR ----

pub(super) struct FlowPair;

impl Law for FlowPair {
    fn id(&self) -> &str {
        "FLOW-PAIR"
    }

    fn check(&self, input: &Input) -> Result {
        let w = World::new(input);
        let mut res = Result::default();
        for r in w.rel_list {
            for t in &r.translations {
                for (name, ctx, decl) in
                    [("from", &r.upstream, &t.from), ("to", &r.downstream, &t.to)]
                {
                    let Some(model) = w.conv(&format!("{ctx}.{}", t.value)) else {
                        res.unobserved.push(Unobserved {
                            what: format!("{} の {} の照合（FLOW-PAIR）", t.id, name),
                            reason: format!("{} の {} に規約（convention）が無い", ctx, t.value),
                        });
                        continue;
                    };
                    let keys = flow::diff(decl, model);
                    if keys.is_empty() {
                        continue;
                    }
                    res.findings.push(Finding {
                        law: "FLOW-PAIR".into(),
                        gap: report::GAP_PATH.into(),
                        severity: report::SEVERITY_ERROR.into(),
                        degree: keys.len() as f64,
                        strength: report::STRENGTH_VERIFIED.into(),
                        message: format!(
                            "{} の {}（{}）が、{} の {} の規約（{}）と違います",
                            t.id,
                            name,
                            format_conv(&keys, decl),
                            ctx,
                            t.value,
                            format_conv(&keys, model)
                        ),
                        question: "変換の宣言と、モデルの規約のどちらが正しいですか。モデルの規約を変えたなら、変換も直しますか".into(),
                        facts: w.facts(&[t.id.clone(), format!("{ctx}.{}", t.value)]),
                        trace: traces(&[w.pos(&t.id), w.vo_pos(ctx, &t.value)]),
                        ..Default::default()
                    });
                }
            }
        }
        res
    }
}

// ---- FLOW-UNTRANSLATED ----

pub(super) struct FlowUntranslated;

impl Law for FlowUntranslated {
    fn id(&self) -> &str {
        "FLOW-UNTRANSLATED"
    }

    fn check(&self, input: &Input) -> Result {
        let w = World::new(input);
        let mut res = Result::default();
        for f in &input.spec.flows {
            let fl = &f.value;
            let mut ran = false;
            for i in 1..fl.steps.len() {
                let (prev, cur) = (&fl.steps[i - 1].context, &fl.steps[i].context);
                let Some(r) = w.rels.get(fl.steps[i].via.as_str()).copied() else {
                    continue; // 参照の誤りは SPEC-ID が出す
                };
                let up = w.conv(&format!("{prev}.{}", fl.carries));
                let down = w.conv(&format!("{cur}.{}", fl.carries));
                let (Some(up), Some(down)) = (up, down) else {
                    let missing = if up.is_some() { cur } else { prev };
                    res.unobserved.push(Unobserved {
                        what: format!(
                            "{} の {} → {} の照合（FLOW-UNTRANSLATED）",
                            fl.id, prev, cur
                        ),
                        reason: format!("{} の {} に規約（convention）が無い", missing, fl.carries),
                    });
                    continue;
                };
                ran = true;
                let changed = flow::diff(up, down);
                if changed.is_empty() {
                    continue;
                }
                let t = translation_for(r, &fl.carries);
                let uncovered: Vec<String> = match t {
                    Some(t) => changed
                        .into_iter()
                        .filter(|k| !t.from.contains_key(k) && !t.to.contains_key(k))
                        .collect(),
                    None => changed,
                };
                if uncovered.is_empty() {
                    continue;
                }
                let msg = match t {
                    Some(t) => format!(
                        "{} の {} → {} で、{} の規約（{} → {}）が変わるのに、変換 {} に書かれていません",
                        fl.id,
                        prev,
                        cur,
                        fl.carries,
                        format_conv(&uncovered, up),
                        format_conv(&uncovered, down),
                        t.id
                    ),
                    None => format!(
                        "{} の {} → {} で、{} の規約（{} → {}）が変わるのに、関係 {} に変換がありません",
                        fl.id,
                        prev,
                        cur,
                        fl.carries,
                        format_conv(&uncovered, up),
                        format_conv(&uncovered, down),
                        r.id
                    ),
                };
                res.findings.push(Finding {
                    law: "FLOW-UNTRANSLATED".into(),
                    gap: report::GAP_PATH.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: uncovered.len() as f64,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: msg,
                    question: format!("{prev} と {cur} で {} の規約が違うのは意図したものですか。意図したなら、どう移すかを変換に書けますか", fl.carries),
                    facts: w.facts(&[fl.id.clone(), r.id.clone(), format!("{prev}.{}", fl.carries), format!("{cur}.{}", fl.carries)]),
                    trace: traces(&[w.pos(&fl.id), w.pos(&r.id)]),
                    ..Default::default()
                });
            }
            if ran {
                append_once(&mut res.assumptions, ASSUME_FLOWS_COMPLETE);
            }
        }
        res
    }
}

// ---- ROUTE-DECL ----

pub(super) struct RouteDecl;

impl Law for RouteDecl {
    fn id(&self) -> &str {
        "ROUTE-DECL"
    }

    fn check(&self, input: &Input) -> Result {
        let w = World::new(input);
        let mut res = Result::default();
        for r in w.rel_list {
            let mut by_value: BTreeMap<&str, Vec<&Translation>> = BTreeMap::new();
            let mut order: Vec<&str> = vec![];
            for t in &r.translations {
                if !by_value.contains_key(t.value.as_str()) {
                    order.push(&t.value);
                }
                by_value.entry(&t.value).or_default().push(t);
            }
            for v in order {
                let ts = &by_value[v];
                for t in &ts[1..] {
                    if same_translation(ts[0], t) {
                        continue;
                    }
                    res.findings.push(Finding {
                        law: "ROUTE-DECL".into(),
                        gap: report::GAP_ROUTE.into(),
                        severity: report::SEVERITY_ERROR.into(),
                        degree: 1.0,
                        strength: report::STRENGTH_VERIFIED.into(),
                        message: format!("関係 {} に、{} の変換 {} と {} が、互いに違う内容で宣言されています", r.id, v, ts[0].id, t.id),
                        question: "どちらの変換が正しいですか。使い分けがあるなら、関係を分けて宣言できますか".into(),
                        facts: w.facts(&[&ts[0].id, &t.id]),
                        trace: traces(&[w.pos(&ts[0].id), w.pos(&t.id)]),
                        ..Default::default()
                    });
                }
            }
        }
        res
    }
}

fn same_translation(a: &Translation, b: &Translation) -> bool {
    a.source == b.source && same_map(&a.from, &b.from) && same_map(&a.to, &b.to)
}

/// Go の比べ方（無いキーは空文字として比べる）。
fn same_map(a: &Conv, b: &Conv) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .all(|(k, v)| b.get(k).map(String::as_str).unwrap_or("") == v)
}
