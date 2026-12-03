//! 影響範囲を求める（04 の「影響範囲」）。
//! 影響範囲は予測ではなく、今の仕様と観測事実のつながりからたどった結果。たどり着けないものに影響が無いとは言わない。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::fact::{self, Fact};
use crate::gojson::{ToJson, Value};
use crate::report::Unobserved;
use crate::signoff;
use crate::spec::Spec;

/// 影響範囲。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Impact {
    pub origin: Vec<String>,
    /// 影響ありの仕様の要素
    pub spec: Vec<String>,
    /// 影響ありのコード（出どころ付き）
    pub code: Vec<String>,
    pub tests: Vec<String>,
    /// たどれない部分
    pub untraceable: Vec<String>,
    /// 戻る工程と、確認し直す部分集合（起点の要素がある場所だけから決める）
    pub rework: Rework,
    pub non_claims: Vec<String>,
}

/// 仕様を書く工程（05 の表の 1〜4）。変更が及ぶ要素がどの工程の成果物かで、戻る工程が決まる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// 工程の番号
    pub number: i64,
    /// 工程の名前
    pub title: &'static str,
    /// その工程の部分集合の種類（field・strategy・model・feature）
    pub bundle: &'static str,
}

impl Step {
    /// 「2 戦略設計」の形。
    pub fn label(&self) -> String {
        format!("{} {}", self.number, self.title)
    }
}

pub const STEPS: &[Step] = &[
    Step { number: 1, title: "視野を決める", bundle: "field" },
    Step { number: 2, title: "戦略設計", bundle: "strategy" },
    Step { number: 3, title: "戦術設計", bundle: "model" },
    Step { number: 4, title: "機能仕様", bundle: "feature" },
];

/// 仕様のファイルが、どの工程の成果物か（04 の「部分集合」の表と同じ分け方）。
fn step_of_file(file: &str) -> Option<&'static Step> {
    let i = if file == "spec/field.yaml" {
        0
    } else if file.starts_with("spec/strategic/") || file.starts_with("spec/flows/") {
        1
    } else if file.starts_with("spec/contexts/") || file == "spec/laws.yaml" || file == "spec/polestars.yaml" {
        2
    } else if file.starts_with("spec/features/") {
        3
    } else {
        return None;
    };
    Some(&STEPS[i])
}

/// 要素（ID か名前。`コンテキスト.名前` の形でもよい）がある仕様のファイル。無ければ空。
fn element_file(s: &Spec, el: &str) -> String {
    let f = signoff::pos_file(s, el);
    if !f.is_empty() {
        return f;
    }
    match el.split_once('.') {
        Some((ctx, name)) if s.models.iter().any(|m| m.value.context == ctx) => signoff::pos_file(s, name),
        _ => String::new(),
    }
}

/// 要素が、どの工程の成果物か。仕様に無い要素・工程の成果物でない要素（観測記録など）は None。
pub fn element_step(s: &Spec, el: &str) -> Option<&'static Step> {
    step_of_file(&element_file(s, el))
}

/// 確認し直す部分集合の 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct ReBundle {
    pub bundle: String,
    /// 確認の方法（審査・承認）
    pub kind: String,
    /// 確認し直す理由
    pub reason: String,
}

/// 戻る工程と、確認し直す部分集合。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rework {
    /// 戻る工程（要素ごとの工程のうち、いちばん前のもの）。どの要素の工程も決まらなければ None
    pub step: Option<&'static Step>,
    /// 要素ごとの工程
    pub elements: Vec<(String, Option<&'static Step>)>,
    pub bundles: Vec<ReBundle>,
}

pub const REASON_DIRECT: &str = "起点の要素があるファイルを含む";
pub const REASON_CHAINED: &str = "前の工程を確認し直すため";

/// 起点の要素から、戻る工程と、確認し直す部分集合を求める。
/// 見るのは、要素がどのファイルにあるかだけ（変更の中身は見ない）。
/// 部分集合は、審査・承認が失効する規則（04 の「失効」）と同じ分け方で選ぶ：
/// 要素のあるファイルを含む部分集合と、それを前の工程にする部分集合。
pub fn rework(s: &Spec, elements: &[String]) -> Rework {
    let mut res = Rework::default();
    let mut touched: BTreeSet<String> = BTreeSet::new();
    for el in elements {
        let file = element_file(s, el);
        let st = step_of_file(&file);
        if st.is_some() {
            touched.insert(file);
        }
        res.elements.push((el.clone(), st));
    }
    res.step = res.elements.iter().filter_map(|(_, st)| *st).min_by_key(|st| st.number);
    if touched.is_empty() {
        return res;
    }
    let mut again: BTreeSet<String> = BTreeSet::new();
    for b in signoff::all_bundles(s).into_iter().filter(|b| !b.starts_with("change:")) {
        let direct = signoff::files(s, &b).is_ok_and(|fs| fs.iter().any(|f| touched.contains(f)));
        let reason = if direct {
            REASON_DIRECT
        } else if again.contains(&signoff::previous_bundle(&b)) {
            REASON_CHAINED
        } else {
            continue;
        };
        let kind = signoff::parse(&b).map(|(st, _)| signoff::kind_text(st.kind)).unwrap_or("");
        res.bundles.push(ReBundle { bundle: b.clone(), kind: kind.into(), reason: reason.into() });
        again.insert(b);
    }
    res
}

impl ToJson for Rework {
    fn to_json(&self) -> Value {
        let step = |st: &Option<&'static Step>| match st {
            Some(st) => Value::Obj(vec![
                ("number".into(), Value::Int(st.number)),
                ("title".into(), Value::str(st.title)),
                ("bundle".into(), Value::str(st.bundle)),
            ]),
            None => Value::Null,
        };
        Value::Obj(vec![
            ("step".into(), step(&self.step)),
            (
                "elements".into(),
                Value::Arr(self.elements.iter().map(|(e, st)| Value::Obj(vec![("element".into(), Value::str(e.as_str())), ("step".into(), step(st))])).collect()),
            ),
            (
                "bundles".into(),
                Value::Arr(
                    self.bundles
                        .iter()
                        .map(|b| {
                            Value::Obj(vec![
                                ("bundle".into(), Value::str(b.bundle.as_str())),
                                ("kind".into(), Value::str(b.kind.as_str())),
                                ("reason".into(), Value::str(b.reason.as_str())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
}

/// 原因の種類が correction（初期の要求定義の不備の訂正）の変更要求の集計。
/// 同じ工程・同じ要素に溜まっていれば、要求の決め方が合わなくなっている兆しとして読む（判断は人がする）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corrections {
    /// correction の変更要求の ID
    pub changes: Vec<String>,
    /// 工程ごとの件数（工程の順。1 つの変更要求は、工程ごとに 1 回だけ数える）
    pub by_step: Vec<(&'static Step, usize)>,
    /// 要素ごとの件数（多い順、同じなら名前の順）
    pub by_element: Vec<(String, usize)>,
    /// 原因の種類が書かれていない変更要求の数（数えていない分）
    pub without_cause: usize,
}

/// correction の変更要求を、工程ごと・要素ごとに数える。
pub fn corrections(s: &Spec) -> Corrections {
    let mut res = Corrections::default();
    let mut steps: BTreeMap<i64, usize> = BTreeMap::new();
    let mut elements: BTreeMap<String, usize> = BTreeMap::new();
    for c in &s.changes {
        let ch = &c.value;
        if ch.cause.is_empty() {
            res.without_cause += 1;
        }
        if ch.cause != crate::spec::CAUSE_CORRECTION {
            continue;
        }
        res.changes.push(ch.id.clone());
        let affects: BTreeSet<&String> = ch.affects.iter().collect();
        let mut seen: BTreeSet<i64> = BTreeSet::new();
        for a in affects {
            *elements.entry(a.clone()).or_default() += 1;
            if let Some(st) = element_step(s, a)
                && seen.insert(st.number)
            {
                *steps.entry(st.number).or_default() += 1;
            }
        }
    }
    res.by_step = STEPS.iter().filter_map(|st| steps.get(&st.number).map(|n| (st, *n))).collect();
    res.by_element = elements.into_iter().collect();
    res.by_element.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    res
}

impl ToJson for Impact {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("origin".into(), Value::strs(&self.origin)),
            ("spec".into(), Value::strs(&self.spec)),
            ("code".into(), Value::strs(&self.code)),
            ("tests".into(), Value::strs(&self.tests)),
            ("untraceable".into(), Value::strs(&self.untraceable)),
            ("rework".into(), self.rework.to_json()),
            ("non_claims".into(), Value::strs(&self.non_claims)),
        ])
    }
}

#[derive(Default)]
struct Graph {
    edges: BTreeMap<String, BTreeSet<String>>,
}

impl Graph {
    /// a を変えると b に影響が及ぶ、という向きのつながりを足す。
    fn add(&mut self, a: &str, b: &str) {
        if a.is_empty() || b.is_empty() || a == b {
            return;
        }
        self.edges.entry(a.to_string()).or_default().insert(b.to_string());
        self.edges.entry(b.to_string()).or_default();
    }
    fn has(&self, n: &str) -> bool {
        self.edges.contains_key(n)
    }
}

// 節点の名前：仕様の ID はそのまま、コンテキストは ctx:、名前で呼ぶ要素は el:ctx.Name、コードは code:、テストは test:。
fn ctx_n(c: &str) -> String {
    format!("ctx:{c}")
}

/// 起点（変更要求の ID か、仕様の要素の ID・名前）から影響範囲を求める。
pub fn compute(s: &Spec, facts: &[Fact], unobserved: &[Unobserved], origin: &str) -> Result<Impact, String> {
    let mut g = Graph::default();
    // 名前 → 節点（同じ名前が複数のコンテキストにあり得る）
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Some(cm) = &s.context_map {
        for r in &cm.value.relations {
            // 関係を変えると、下流が受け取るものが変わる。上流には及ばないので、下流にだけつなぐ。
            g.add(&r.id, &ctx_n(&r.downstream));
            for t in &r.translations {
                g.add(&t.id, &r.id);
                g.add(&t.id, &ctx_n(&r.downstream));
            }
        }
    }
    for m in &s.models {
        let ctx = &m.value.context;
        for a in &m.value.aggregates {
            let n = format!("el:{ctx}.{}", a.name);
            names.entry(a.name.clone()).or_default().push(n.clone());
            for inv in &a.invariants {
                g.add(&inv.id, &n);
            }
            g.add(&n, &ctx_n(ctx));
        }
        for vo in &m.value.value_objects {
            let n = format!("el:{ctx}.{}", vo.name);
            names.entry(vo.name.clone()).or_default().push(n.clone());
            g.add(&n, &ctx_n(ctx));
        }
        for p in &m.value.policies {
            g.add(&p.id, &ctx_n(ctx));
        }
    }
    for f in &s.flows {
        for st in &f.value.steps {
            if !st.via.is_empty() {
                g.add(&st.via, &f.value.id); // 関係を変えると、それを通る流れに及ぶ
            }
        }
        for e in &f.value.end_to_end {
            g.add(&f.value.id, &e.id);
        }
    }
    for f in &s.features {
        let fid = &f.value.id;
        for r in &f.value.requirements {
            g.add(fid, &r.id);
            if let Some(t) = &r.touches {
                // 流れや要素を変えると、それに触れる機能仕様に及ぶ（逆向きにはたどらない）
                for fl in &t.flows {
                    g.add(fl, fid);
                }
                for el in &t.elements {
                    if s.id_pos.contains_key(el) {
                        g.add(el, fid);
                    }
                    for n in names.get(el).into_iter().flatten() {
                        g.add(n, fid);
                    }
                }
            }
        }
        for a in &f.value.acceptance {
            g.add(fid, &a.id);
        }
    }
    let mut code_label: BTreeMap<String, String> = BTreeMap::new();
    for f in facts {
        let v = &f.content.value;
        let sget = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let mut ctx = sget("context");
        if f.kind == "component" && (f.predicate == "is_package" || f.predicate == "is_unit") && !ctx.is_empty() {
            let n = format!("code:{}", f.subject);
            code_label.insert(n.clone(), format!("{}（{}）", f.subject, origin_text(f)));
            g.add(&ctx_n(&ctx), &n);
        } else if f.kind == "trace" && f.predicate == "tested_by" {
            let file = sget("file");
            let n = format!("test:{file}");
            code_label.insert(n.clone(), file);
            g.add(&f.subject, &n);
        } else if f.content.evidence.origin == fact::ORIGIN_VISUAL {
            let mut file = f.content.evidence.source.as_str();
            if let Some(i) = file.rfind(':') {
                file = &file[..i];
            }
            if ctx.is_empty() {
                ctx = sget("from_context");
            }
            if !ctx.is_empty() {
                let n = format!("code:{file}");
                code_label.entry(n.clone()).or_insert_with(|| format!("{file}（目視）"));
                g.add(&ctx_n(&ctx), &n);
            }
        }
    }

    // 起点
    let mut starts: Vec<String> = vec![];
    for c in &s.changes {
        if c.value.id == origin {
            starts.extend(c.value.affects.iter().cloned());
        }
    }
    let from_change = !starts.is_empty();
    if starts.is_empty() {
        starts = vec![origin.to_string()];
    }
    let mut nodes: Vec<String> = vec![];
    // つながりに載っていない起点（法則・イベントなど、たどる規則を持たない要素）
    let mut loose: Vec<String> = vec![];
    for st in &starts {
        if g.has(st) {
            nodes.push(st.clone());
        } else if let Some(ns) = names.get(st).filter(|ns| !ns.is_empty()) {
            nodes.extend(ns.iter().cloned());
        } else if g.has(&ctx_n(st)) {
            nodes.push(ctx_n(st));
        } else if st.contains('.') && g.has(&format!("el:{st}")) {
            nodes.push(format!("el:{st}"));
        } else {
            loose.push(st.clone());
        }
    }
    // 変更要求が起点なら、たどれる要素が 1 つも無くても、戻る工程とたどれない部分は出す
    if nodes.is_empty() && !from_change {
        return Err(format!("起点 {origin} が、仕様にも変更要求にもありません"));
    }

    // たどる。コンテキストからは、そのコンテキストのコードとテストへだけ進み、ほかの要素へは広げない
    // （コンテキストを経由すると、ほぼすべてに届いてしまい、影響範囲の意味がなくなるため）。
    let mut seen: BTreeSet<String> = nodes.iter().cloned().collect();
    let mut queue: VecDeque<String> = nodes.into_iter().collect();
    while let Some(n) = queue.pop_front() {
        for m in g.edges.get(&n).into_iter().flatten() {
            if seen.contains(m) {
                continue;
            }
            if n.starts_with("ctx:") && !m.starts_with("code:") {
                continue;
            }
            seen.insert(m.clone());
            queue.push_back(m.clone());
        }
    }

    let mut res = Impact { rework: rework(s, &starts), origin: starts, ..Default::default() };
    let mut reached: BTreeSet<String> = BTreeSet::new();
    for n in &seen {
        if n.starts_with("code:") {
            res.code.push(code_label.get(n).cloned().unwrap_or_default());
        } else if n.starts_with("test:") {
            res.tests.push(code_label.get(n).cloned().unwrap_or_default());
        } else if let Some(c) = n.strip_prefix("ctx:") {
            reached.insert(c.to_string());
        } else if let Some(e) = n.strip_prefix("el:") {
            res.spec.push(e.to_string());
        } else {
            res.spec.push(n.clone());
        }
    }
    for c in &reached {
        res.spec.push(format!("コンテキスト {c}"));
    }
    res.spec.sort();
    res.code.sort();
    res.tests.sort();

    if let Some(fd) = &s.field {
        for o in &fd.value.out_of_field {
            res.untraceable.push(format!("{}（視野外）", o.item));
        }
    }
    for u in unobserved {
        if reached.iter().any(|c| u.what.contains(c.as_str())) {
            res.untraceable.push(format!("{}（{}）", u.what, u.reason));
        }
    }
    for l in &loose {
        res.untraceable.push(format!("{l}（{LOOSE}）"));
    }
    res.untraceable.sort();
    res.non_claims = vec![
        "影響範囲は予測ではなく、今の仕様と観測事実のつながりからたどった結果です".into(),
        "たどれない部分に、影響が無いとは言いません".into(),
        "戻る工程と確認し直す部分集合は、起点の要素がある場所だけから決めています（変更の中身は見ていません）".into(),
    ];
    Ok(res)
}

/// つながりに載っていない起点に付ける理由。
pub const LOOSE: &str = "つながりをたどる規則が無い要素";

/// 仕様とコードを観測して、影響範囲を求める（sdh impact と、変更要求の要チェック項目が使う）。
pub fn observe_and_compute(s: &Spec, tool_version: &str, origin: &str) -> Result<Impact, String> {
    let facts = crate::check::observe(&s.root, tool_version).map(|x| x.0).unwrap_or_default();
    let r = crate::check::run(&s.root, tool_version).map_err(|e| e.to_string())?;
    compute(s, &facts, &r.unobserved, origin)
}

fn origin_text(f: &Fact) -> &'static str {
    match f.content.evidence.origin.as_str() {
        fact::ORIGIN_TELESCOPE => "望遠鏡",
        fact::ORIGIN_VISUAL => "目視",
        _ => "仕様",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fact::Evidence;
    use crate::vmap;

    #[test]
    fn traces_spec_and_code() {
        let root = std::env::temp_dir().join(format!("sdh-impact-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w = |p: &str, s: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        w("spec/harness.yaml", "format: sdh/harness@1\n");
        w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nout_of_field:\n  - { item: 外部, reason: r }\n");
        w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n  - { name: b }\n");
        w("spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Order\n    invariants:\n      - { id: INV-0001, statement: s, rationale: r }\n");
        w(
            "spec/features/FEAT-0001.yaml",
            "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - id: REQ-0001\n    ears: e\n    rationale: r\n    touches: { context: a, elements: [Order] }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001, given: g, when: w, then: t }\n",
        );
        w("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [x]\nkind: k\naffects: [Order]\nrationale: r\n");
        let (s, _) = crate::spec::load(&root).unwrap();
        let ev = Evidence { origin: fact::ORIGIN_TELESCOPE.into(), source: "src/a/order.go:1".into(), ..Default::default() };
        let facts = vec![
            Fact::new("component", "structure", "src/a", "is_package", vmap! {"context" => "a"}, ev.clone()),
            Fact::new("trace", "verification", "AC-0001-01", "tested_by", vmap! {"test" => "TestX", "file" => "src/a/order_test.go"}, ev.clone()),
            Fact::new("component", "structure", "src/b", "is_package", vmap! {"context" => "b"}, ev),
        ];
        let un = vec![Unobserved { what: "src/a/x.cob".into(), reason: "読めない".into() }, Unobserved { what: "zzz".into(), reason: "r".into() }];
        let r = compute(&s, &facts, &un, "CHG-0001").unwrap();
        assert_eq!(r.origin, vec!["Order"]);
        assert_eq!(r.spec, vec!["AC-0001-01", "FEAT-0001", "REQ-0001", "a.Order", "コンテキスト a"]);
        assert_eq!(r.code, vec!["src/a（望遠鏡）"]);
        assert_eq!(r.tests, vec!["src/a/order_test.go"]);
        assert_eq!(r.untraceable, vec!["src/a/x.cob（読めない）", "外部（視野外）"]);
        assert_eq!(compute(&s, &facts, &un, "NOPE").unwrap_err(), "起点 NOPE が、仕様にも変更要求にもありません");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 戻る工程・確認し直す部分集合・不備の訂正の集計に使う、小さな仕様。
    fn small_spec(tag: &str, changes: &[(&str, &str)]) -> (std::path::PathBuf, Spec) {
        let root = std::env::temp_dir().join(format!("sdh-impact-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w = |p: &str, s: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        w("spec/harness.yaml", "format: sdh/harness@1\n");
        w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n");
        w(
            "spec/strategic/context-map.yaml",
            "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n  - { name: b }\nrelations:\n  - { id: REL-0001, upstream: a, downstream: b, pattern: conformist }\n",
        );
        w("spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Order\n    invariants:\n      - { id: INV-0001, statement: s, rationale: r }\n");
        w("spec/contexts/b/model.yaml", "format: sdh/model@1\ncontext: b\naggregates:\n  - name: Ledger\n");
        w("spec/laws.yaml", "format: sdh/laws@1\nlaws:\n  - id: LAW-0001\n    title: t\n    forbid: { kind: relation, subject: { context: a }, predicate: depends_on, object: { context: b } }\n    rationale: r\n");
        w(
            "spec/features/FEAT-0001.yaml",
            "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - id: REQ-0001-01\n    ears: e\n    rationale: r\n    touches: { context: a, elements: [Order] }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }\n",
        );
        w(
            "spec/features/FEAT-0002.yaml",
            "format: sdh/feature@1\nid: FEAT-0002\ntitle: t\nrequirements:\n  - id: REQ-0002-01\n    ears: e\n    rationale: r\n    touches: { context: b, elements: [Ledger] }\nacceptance:\n  - { id: AC-0002-01, requirement: REQ-0002-01, given: g, when: w, then: t }\n",
        );
        for (id, rest) in changes {
            w(&format!("spec/changes/{id}.yaml"), &format!("format: sdh/change@1\nid: {id}\ntitle: t\nsources: [x]\nkind: modify\nrationale: r\n{rest}"));
        }
        let (s, _) = crate::spec::load(&root).unwrap();
        (root, s)
    }

    fn bundles(r: &Rework) -> Vec<(&str, &str)> {
        r.bundles.iter().map(|b| (b.bundle.as_str(), b.reason.as_str())).collect()
    }

    #[test]
    fn rework_goes_back_to_the_earliest_step() {
        let (root, s) = small_spec("rework", &[("CHG-0001", "affects: [REL-0001, Order]\n"), ("CHG-0002", "affects: [LAW-0001]\n")]);
        // 戦略設計の要素（関係）と戦術設計の要素（集約）：いちばん前の戦略設計へ戻る
        let r = compute(&s, &[], &[], "CHG-0001").unwrap().rework;
        assert_eq!(r.step.map(|st| st.label()), Some("2 戦略設計".to_string()));
        assert_eq!(r.elements.iter().map(|(e, st)| (e.as_str(), st.map(|st| st.number))).collect::<Vec<_>>(), vec![("REL-0001", Some(2)), ("Order", Some(3))]);
        assert_eq!(
            bundles(&r),
            vec![
                ("strategy", REASON_DIRECT),
                ("model", REASON_DIRECT),
                ("feature:FEAT-0001", REASON_DIRECT),
                ("verify:FEAT-0001", REASON_DIRECT),
                ("feature:FEAT-0002", REASON_CHAINED),
                ("verify:FEAT-0002", REASON_CHAINED),
            ]
        );
        assert_eq!(r.bundles[0].kind, "審査");
        assert_eq!(r.bundles[1].kind, "承認");

        // 機能仕様の要素だけ：機能仕様へ戻り、視野・戦略設計・戦術設計と、ほかの機能仕様は確認し直さない
        let r = compute(&s, &[], &[], "REQ-0001-01").unwrap().rework;
        assert_eq!(r.step.map(|st| st.number), Some(4));
        assert_eq!(bundles(&r), vec![("feature:FEAT-0001", REASON_DIRECT), ("verify:FEAT-0001", REASON_DIRECT)]);

        // 法則は、つながりをたどる規則が無い。変更要求が起点なら止めずに、たどれない部分に出し、戻る工程（戦術設計）を出す
        let im = compute(&s, &[], &[], "CHG-0002").unwrap();
        assert_eq!(im.untraceable, vec![format!("LAW-0001（{LOOSE}）")]);
        assert_eq!(im.rework.step.map(|st| st.number), Some(3));
        assert!(im.spec.is_empty());
        // 変更要求でない起点が仕様に無ければ、これまでどおり止める
        assert!(compute(&s, &[], &[], "LAW-0001").is_err());

        // 工程の成果物でない要素（仕様に無い名前）：戻る工程は決まらない
        let r = rework(&s, &["NOPE".to_string()]);
        assert_eq!(r.step, None);
        assert!(r.bundles.is_empty());

        // JSON にも出る
        let j = crate::gojson::marshal(&compute(&s, &[], &[], "CHG-0001").unwrap().to_json());
        assert!(j.contains(r#""rework":{"step":{"number":2,"title":"戦略設計","bundle":"strategy"}"#), "{j}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn corrections_are_counted_by_step_and_element() {
        let (root, s) = small_spec(
            "corrections",
            &[
                ("CHG-0001", "cause: correction\naffects: [REL-0001, Order]\n"),
                ("CHG-0002", "cause: correction\naffects: [Order, INV-0001]\n"),
                ("CHG-0003", "cause: learning\naffects: [Order]\n"),
                ("CHG-0004", "affects: [Ledger]\n"),
            ],
        );
        let c = corrections(&s);
        assert_eq!(c.changes, vec!["CHG-0001", "CHG-0002"]);
        // 1 つの変更要求は、工程ごとに 1 回だけ数える（CHG-0002 は戦術設計の要素が 2 つあるが 1 件）
        assert_eq!(c.by_step.iter().map(|(st, n)| (st.number, *n)).collect::<Vec<_>>(), vec![(2, 1), (3, 2)]);
        assert_eq!(c.by_element, vec![("Order".to_string(), 2), ("INV-0001".to_string(), 1), ("REL-0001".to_string(), 1)]);
        assert_eq!(c.without_cause, 1);
        let _ = std::fs::remove_dir_all(&root);

        // correction が無ければ、何も数えない
        let (root, s) = small_spec("corrections-none", &[("CHG-0001", "cause: environment\naffects: [Order]\n")]);
        assert_eq!(corrections(&s), Corrections::default());
        let _ = std::fs::remove_dir_all(&root);
    }
}
