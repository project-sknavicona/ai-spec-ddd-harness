//! 計算の段の法則：FLOW-THROUGH と ROUTE-CONSISTENT。

use std::collections::{BTreeMap, BTreeSet};

use super::flowlaws::{ASSUME_FLOWS_COMPLETE, World, append_once, traces, translation_for};
use super::{Input, Law, Result};
use crate::flow::{self, Amount, Chain, Hop};
use crate::gojson::Value;
use crate::report::{self, Finding, Unobserved};
use crate::spec::{FlowSearch, Spec};

/// 同じ 2 つのコンテキストの間で数える道の上限。超えた分は未観測にする。
const MAX_ROUTES: usize = 64;

impl World<'_> {
    /// コンテキストの並びと、その間の関係から、計算できる道を作る。
    /// 計算できないときは、理由を返す（その道の計算の段は未観測になる）。
    fn build_chain<S: AsRef<str>, R: AsRef<str>>(
        &self,
        value: &str,
        ctxs: &[S],
        rel_ids: &[R],
    ) -> std::result::Result<Chain, String> {
        let mut c = Chain::default();
        let c0 = ctxs[0].as_ref();
        let Some(first) = self.conv(&format!("{c0}.{value}")) else {
            return Err(format!("{c0} の {value} に規約（convention）が無い"));
        };
        let (calc, why) = flow::to_calc(first);
        if !why.is_empty() {
            return Err(format!("{c0}：{why}"));
        }
        let mut unit = calc.unit.clone();
        c.hops.push(Hop {
            context: c0.to_string(),
            calc,
            raw: true,
        });
        for i in 1..ctxs.len() {
            let ci = ctxs[i].as_ref();
            let Some(model) = self.conv(&format!("{ci}.{value}")) else {
                return Err(format!("{ci} の {value} に規約（convention）が無い"));
            };
            let mut conv = model.clone();
            let mut raw = false;
            if let Some(r) = self.rels.get(rel_ids[i - 1].as_ref())
                && let Some(t) = translation_for(r, value)
            {
                conv = flow::merge(model, &t.to);
                raw = t.source == "raw";
            }
            let (calc, why) = flow::to_calc(&conv);
            if !why.is_empty() {
                return Err(format!("{ci}：{why}"));
            }
            if !unit.is_empty() && !calc.unit.is_empty() && unit != calc.unit {
                return Err(format!(
                    "単位が {} から {} に変わる（単位の換算は、このバージョンでは計算できない）",
                    unit, calc.unit
                ));
            }
            if !calc.unit.is_empty() {
                unit = calc.unit.clone();
            }
            c.hops.push(Hop {
                context: ci.to_string(),
                calc,
                raw,
            });
        }
        Ok(c)
    }
}

/// 既定の範囲に、検査範囲と流れの search を重ねる（06 の Q6）。
fn range_for(s: &Spec, local: Option<&FlowSearch>) -> flow::Range {
    let mut r = flow::DEFAULT_RANGE;
    if let Some(f) = &s.field {
        r = overlay(r, f.value.search.as_ref());
    }
    overlay(r, local)
}

fn overlay(mut r: flow::Range, fs: Option<&FlowSearch>) -> flow::Range {
    let Some(fs) = fs else { return r };
    if fs.seed != 0 {
        r.seed = fs.seed as u64;
    }
    if fs.min_lines > 0 {
        r.min_lines = fs.min_lines as i64;
    }
    if fs.max_lines > 0 {
        r.max_lines = fs.max_lines as i64;
    }
    if fs.min_value > 0.0 {
        r.min_value = flow::from_float(fs.min_value);
    }
    if fs.max_value > 0.0 {
        r.max_value = flow::from_float(fs.max_value);
    }
    if fs.trials > 0 {
        r.trials = fs.trials as i64;
    }
    if r.max_lines < r.min_lines {
        r.max_lines = r.min_lines;
    }
    r
}

fn inputs_for(chains: &[Chain], r: &flow::Range) -> (Vec<Vec<Amount>>, usize) {
    let scales: Vec<i32> = chains.iter().flat_map(|c| c.scales()).collect();
    let mut b = flow::boundary_inputs(&scales);
    let nb = b.len();
    b.extend(flow::random_inputs(r));
    (b, nb)
}

fn floats(xs: &[Amount]) -> Value {
    Value::Arr(xs.iter().map(|a| Value::Float(a.float())).collect())
}

// ---- FLOW-THROUGH ----

pub(super) struct FlowThrough;

impl Law for FlowThrough {
    fn id(&self) -> &str {
        "FLOW-THROUGH"
    }

    fn check(&self, input: &Input) -> Result {
        let w = World::new(input);
        let mut res = Result::default();
        for f in &input.spec.flows {
            let fl = &f.value;
            if fl.end_to_end.is_empty() || fl.steps.is_empty() {
                continue;
            }
            let ctxs: Vec<&str> = fl.steps.iter().map(|st| st.context.as_str()).collect();
            let vias: Vec<&str> = fl.steps.iter().skip(1).map(|st| st.via.as_str()).collect();
            if vias.iter().any(|v| !w.rels.contains_key(v)) {
                continue; // 参照の誤りは SPEC-ID が出す
            }
            let chain = match w.build_chain(&fl.carries, &ctxs, &vias) {
                Ok(c) => c,
                Err(why) => {
                    res.unobserved.push(Unobserved {
                        what: format!("{} の計算（FLOW-THROUGH）", fl.id),
                        reason: why,
                    });
                    continue;
                }
            };
            append_once(&mut res.assumptions, ASSUME_FLOWS_COMPLETE);
            let rng = range_for(input.spec, fl.search.as_ref());
            let chains = [chain];
            let (inputs, nb) = inputs_for(&chains, &rng);
            let last = ctxs.len() - 1;
            let mut subjects: Vec<String> = vec![fl.id.clone()];
            subjects.extend(vias.iter().map(|v| v.to_string()));
            subjects.extend(ctxs.iter().map(|c| format!("{c}.{}", fl.carries)));
            for e in &fl.end_to_end {
                let tol = flow::from_float(e.tolerance);
                let o = flow::search(&chains, &inputs, tol, &|v: &[Vec<Amount>]| {
                    (v[0][last] - v[0][0]).abs()
                });
                let Some(counter) = &o.counter else {
                    res.assumptions.push(format!(
                        "{} の {}（FLOW-THROUGH）は、境目の値 {} 組と、{} で試し、反例なし",
                        fl.id,
                        e.id,
                        nb,
                        rng.describe()
                    ));
                    continue;
                };
                // Go の map[string]any：キーの順に並ぶ。同じキーは後のものが勝つ
                let mut ce: Vec<(String, Value)> = vec![("lines".into(), floats(counter))];
                for (i, c) in ctxs.iter().enumerate() {
                    ce.push((c.to_string(), Value::Float(o.counter_at[0][i].float())));
                }
                res.findings.push(Finding {
                    law: "FLOW-THROUGH".into(),
                    gap: report::GAP_PATH.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: o.max_dev.float(),
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!(
                        "{} の通しの約束 {}（ずれ {} 以内）が成り立ちません。{} が {}、{} が {} です",
                        fl.id,
                        e.id,
                        flow::from_float(e.tolerance),
                        ctxs[0],
                        o.counter_at[0][0],
                        ctxs[last],
                        o.counter_at[0][last]
                    ),
                    question: format!("{} の端数処理を {} と一致させない理由はありますか。一致させないなら、通しの約束の許容差を見直しますか", ctxs[last], ctxs[0]),
                    counterexample: Some(Value::map(ce)),
                    facts: w.facts(&subjects),
                    trace: traces(&[w.pos(&fl.id), w.pos(&e.id)]),
                    ..Default::default()
                });
            }
        }
        res
    }
}

// ---- ROUTE-CONSISTENT ----

pub(super) struct RouteConsistent;

#[derive(Clone)]
struct Edge<'a> {
    to: &'a str,
    rel: &'a str,
}

#[derive(Clone, Default)]
struct Route<'a> {
    ctxs: Vec<&'a str>,
    rels: Vec<&'a str>,
}

type Graph<'a> = BTreeMap<&'a str, Vec<Edge<'a>>>;

/// a から辿れる道を、行き先ごとに集める（同じコンテキストを 2 度通らない）。
fn walk<'a>(
    g: &Graph<'a>,
    cur: &'a str,
    r: &Route<'a>,
    seen: &mut BTreeSet<&'a str>,
    routes: &mut BTreeMap<&'a str, Vec<Route<'a>>>,
    targets: &mut Vec<&'a str>,
) {
    let Some(edges) = g.get(cur) else { return };
    for e in edges {
        if seen.contains(e.to) {
            continue;
        }
        let mut nr = r.clone();
        nr.ctxs.push(e.to);
        nr.rels.push(e.rel);
        let rs = routes.entry(e.to).or_insert_with(|| {
            targets.push(e.to);
            vec![]
        });
        if rs.len() <= MAX_ROUTES {
            rs.push(nr.clone());
        }
        seen.insert(e.to);
        walk(g, e.to, &nr, seen, routes, targets);
        seen.remove(e.to);
    }
}

impl Law for RouteConsistent {
    fn id(&self) -> &str {
        "ROUTE-CONSISTENT"
    }

    fn check(&self, input: &Input) -> Result {
        let w = World::new(input);
        let mut res = Result::default();

        // 値ごとに、その値を運ぶ関係でグラフを作る。
        let mut values: Vec<&str> = vec![];
        let mut graphs: BTreeMap<&str, Graph> = BTreeMap::new();
        for r in w.rel_list {
            let carried = r
                .carries
                .iter()
                .map(String::as_str)
                .chain(r.translations.iter().map(|t| t.value.as_str()));
            for v in carried {
                let g = graphs.entry(v).or_insert_with(|| {
                    values.push(v);
                    BTreeMap::new()
                });
                let es = g.entry(r.upstream.as_str()).or_default();
                if !es.iter().any(|e| e.rel == r.id) {
                    es.push(Edge {
                        to: &r.downstream,
                        rel: &r.id,
                    });
                }
            }
        }

        let ctx_names: Vec<&str> = match &input.spec.context_map {
            Some(cm) => cm.value.contexts.iter().map(|c| c.name.as_str()).collect(),
            None => vec![],
        };
        let rng = range_for(input.spec, None);
        for v in &values {
            let g = &graphs[v];
            for &a in &ctx_names {
                let mut routes: BTreeMap<&str, Vec<Route>> = BTreeMap::new();
                let mut targets: Vec<&str> = vec![];
                let mut seen: BTreeSet<&str> = BTreeSet::from([a]);
                walk(
                    g,
                    a,
                    &Route {
                        ctxs: vec![a],
                        rels: vec![],
                    },
                    &mut seen,
                    &mut routes,
                    &mut targets,
                );
                for b in &targets {
                    let rs = &routes[b];
                    if rs.len() < 2 {
                        continue;
                    }
                    let what = format!("{a} から {b} への {v} の経路（ROUTE-CONSISTENT）");
                    if rs.len() > MAX_ROUTES {
                        res.unobserved.push(Unobserved {
                            what,
                            reason: format!("経路が {MAX_ROUTES} 本を超える"),
                        });
                        continue;
                    }
                    let mut chains = Vec::with_capacity(rs.len());
                    let mut why = String::new();
                    for r in rs {
                        match w.build_chain(v, &r.ctxs, &r.rels) {
                            Ok(c) => chains.push(c),
                            Err(e) => {
                                why = e;
                                break;
                            }
                        }
                    }
                    if !why.is_empty() {
                        res.unobserved.push(Unobserved { what, reason: why });
                        continue;
                    }
                    append_once(&mut res.assumptions, ASSUME_FLOWS_COMPLETE);
                    let (inputs, nb) = inputs_for(&chains, &rng);
                    let o = flow::search(&chains, &inputs, Amount(0), &|vals: &[Vec<Amount>]| {
                        let first = vals[0][vals[0].len() - 1];
                        let (mut lo, mut hi) = (first, first);
                        for x in &vals[1..] {
                            let end = x[x.len() - 1];
                            if end < lo {
                                lo = end;
                            }
                            if end > hi {
                                hi = end;
                            }
                        }
                        hi - lo
                    });
                    let Some(counter) = &o.counter else {
                        res.assumptions.push(format!(
                            "{a} から {b} への {v} の {} 本の経路（ROUTE-CONSISTENT）は、境目の値 {nb} 組と、{} で試し、反例なし",
                            rs.len(),
                            rng.describe()
                        ));
                        continue;
                    };
                    let mut paths = vec![];
                    let mut labels: Vec<String> = vec![];
                    let mut rels: Vec<&str> = vec![];
                    let mut subjects: Vec<String> = vec![];
                    for (i, r) in rs.iter().enumerate() {
                        let at = &o.counter_at[i];
                        let end = at[at.len() - 1];
                        let label = r.ctxs.join("→");
                        paths.push(Value::map(vec![
                            ("route".to_string(), Value::str(&label)),
                            ("value".to_string(), Value::Float(end.float())),
                        ]));
                        labels.push(format!("{label} で {end}"));
                        rels.extend(r.rels.iter().copied());
                        subjects.extend(r.ctxs.iter().map(|c| format!("{c}.{v}")));
                    }
                    subjects.extend(rels.iter().map(|s| s.to_string()));
                    let mut tr: Vec<String> = vec![];
                    let mut seen_rel: BTreeSet<&str> = BTreeSet::new();
                    for id in &rels {
                        if seen_rel.insert(id) {
                            tr.push(w.pos(id));
                        }
                    }
                    res.findings.push(Finding {
                        law: "ROUTE-CONSISTENT".into(),
                        gap: report::GAP_ROUTE.into(),
                        severity: report::SEVERITY_ERROR.into(),
                        degree: o.max_dev.float(),
                        strength: report::STRENGTH_VERIFIED.into(),
                        message: format!("{a} から {b} への {v} は、経由する経路によって結果が変わります（{}）", labels.join("、")),
                        question: format!("{b} が {v} の値を受け取る経路は、どれが正しいですか。経路ごとに結果が違ってよい理由はありますか"),
                        counterexample: Some(Value::map(vec![("lines".to_string(), floats(counter)), ("paths".to_string(), Value::Arr(paths))])),
                        facts: w.facts(&subjects),
                        trace: traces(&tr),
                        ..Default::default()
                    });
                }
            }
        }
        res
    }
}
