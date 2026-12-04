//! 影響範囲を求める（04 の「影響範囲」）。
//! 影響範囲は予測ではなく、今の仕様と観測事実のつながりからたどった結果。たどり着けないものに影響が無いとは言わない。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::fact::{self, Fact};
use crate::gojson::{ToJson, Value};
use crate::report::Unobserved;
use crate::spec::{Basis, Spec};

/// 影響範囲。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Impact {
    pub origin: Vec<String>,
    /// 根拠から引いたときの、一致した根拠（「ID（種類：参照先）」の形）。ID から引いたときは空。
    pub basis: Vec<String>,
    /// 影響ありの仕様の要素
    pub spec: Vec<String>,
    /// 影響ありのコード（出どころ付き）
    pub code: Vec<String>,
    pub tests: Vec<String>,
    /// 影響ありの受入基準（spec のうち、受入基準の ID だけ）。変更要求の承認の前に、受領証で通っていることを確かめる対象
    pub acceptance: Vec<String>,
    /// 再実行するテスト（影響ありの受入基準に結び付いたテスト）
    pub retests: Vec<Retest>,
    /// 影響ありの目標（品質の目標・運用の項目）。変えた後に見張る所。
    pub monitoring: Vec<String>,
    /// たどれない部分
    pub untraceable: Vec<String>,
    pub non_claims: Vec<String>,
}

/// 再実行するテスト。受入基準と、それに結び付いたテストの名前・ファイル。
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Retest {
    pub acceptance: String,
    /// テストの名前（望遠鏡が読んだもの。受領証を作るときに照らし合わせる名前と同じ）
    pub test: String,
    pub file: String,
}

impl ToJson for Retest {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("acceptance".into(), Value::str(&self.acceptance)),
            ("test".into(), Value::str(&self.test)),
            ("file".into(), Value::str(&self.file)),
        ])
    }
}

impl Impact {
    /// 影響ありの受入基準のうち、結び付いたテストが 1 つも無いもの。
    pub fn untested(&self) -> Vec<String> {
        self.acceptance.iter().filter(|a| !self.retests.iter().any(|r| &r.acceptance == *a)).cloned().collect()
    }
}

impl ToJson for Impact {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("origin".into(), Value::strs(&self.origin)),
            ("basis".into(), Value::strs(&self.basis)),
            ("spec".into(), Value::strs(&self.spec)),
            ("code".into(), Value::strs(&self.code)),
            ("tests".into(), Value::strs(&self.tests)),
            ("acceptance".into(), Value::strs(&self.acceptance)),
            ("retests".into(), self.retests.to_json()),
            ("monitoring".into(), Value::strs(&self.monitoring)),
            ("untraceable".into(), Value::strs(&self.untraceable)),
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

// 節点の名前：仕様の ID はそのまま、コンテキストは ctx:、名前で呼ぶ要素は el:ctx.Name、コードは code:、テストは test:、目標は mon:。
fn ctx_n(c: &str) -> String {
    format!("ctx:{c}")
}

/// 影響範囲の起点。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin<'a> {
    /// 変更要求の ID か、仕様の要素の ID・名前
    Id(&'a str),
    /// 根拠（basis）の参照先。この文字列を参照先に含む根拠を持つ要素が、起点になる
    Basis(&'a str),
}

/// 仕様に書かれた根拠を、持ち主の要素の ID と一緒に集める（ID の順）。
fn bases(s: &Spec) -> Vec<(&str, &Basis)> {
    let mut out: Vec<(&str, &Basis)> = vec![];
    if let Some(cm) = &s.context_map {
        for t in cm.value.relations.iter().flat_map(|r| &r.translations) {
            out.extend(t.basis.iter().map(|b| (t.id.as_str(), b)));
        }
    }
    for m in &s.models {
        for inv in m.value.aggregates.iter().flat_map(|a| &a.invariants) {
            out.extend(inv.basis.iter().map(|b| (inv.id.as_str(), b)));
        }
        for p in &m.value.policies {
            out.extend(p.basis.iter().map(|b| (p.id.as_str(), b)));
        }
    }
    for r in s.features.iter().flat_map(|f| &f.value.requirements) {
        out.extend(r.basis.iter().map(|b| (r.id.as_str(), b)));
    }
    out.sort_by(|a, b| (a.0, &a.1.kind, &a.1.r#ref).cmp(&(b.0, &b.1.kind, &b.1.r#ref)));
    out
}

/// 起点から影響範囲を求める。
pub fn compute(s: &Spec, facts: &[Fact], unobserved: &[Unobserved], origin: Origin) -> Result<Impact, String> {
    let mut g = Graph::default();
    // 要求 → その要求が触れるコンテキスト（起点が要求のときだけ使う）
    let mut req_ctx: BTreeMap<String, String> = BTreeMap::new();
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
                if !t.context.is_empty() {
                    req_ctx.insert(r.id.clone(), t.context.clone());
                }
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
            g.add(&a.requirement, &a.id); // 要求を変えると、その受入基準に及ぶ
        }
    }
    // 目標（品質の目標・運用の項目）。関わる要素を変えると、その目標で見張っているものに及ぶ。目標から先へはたどらない。
    let mut mon_label: BTreeMap<String, String> = BTreeMap::new();
    for (file, t) in s.targets() {
        if t.id.is_empty() {
            continue;
        }
        let n = format!("mon:{}", t.id);
        let what = if s.quality.as_ref().is_some_and(|d| d.path == file) { "品質の目標" } else { "運用の項目" };
        mon_label.insert(n.clone(), format!("{}（{what}）", t.id));
        g.edges.entry(n.clone()).or_default();
        for el in &t.relates_to {
            if s.id_pos.contains_key(el) {
                g.add(el, &n);
            }
            for e in names.get(el).into_iter().flatten() {
                g.add(e, &n);
            }
            if s.name_pos.contains_key(&format!("context:{el}")) {
                g.add(&ctx_n(el), &n);
            }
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
    let mut matched: Vec<String> = vec![];
    let origin = match origin {
        Origin::Id(id) => {
            for c in &s.changes {
                if c.value.id == id {
                    starts.extend(c.value.affects.iter().cloned());
                }
            }
            if starts.is_empty() {
                starts = vec![id.to_string()];
            }
            id
        }
        Origin::Basis(q) => {
            let q = q.trim();
            if q.is_empty() {
                return Err("根拠の参照先が空です".into());
            }
            let all = bases(s);
            for (id, b) in &all {
                if !b.r#ref.contains(q) {
                    continue;
                }
                matched.push(format!("{id}（{}：{}）", b.kind, b.r#ref));
                if !starts.iter().any(|x| x == id) {
                    starts.push(id.to_string());
                }
            }
            if starts.is_empty() {
                let refs: BTreeSet<&str> = all.iter().map(|(_, b)| b.r#ref.as_str()).collect();
                let hint = if refs.is_empty() {
                    "仕様に根拠（basis）が 1 つも書かれていません".to_string()
                } else {
                    format!("仕様に書かれている参照先：{}", refs.into_iter().collect::<Vec<_>>().join("・"))
                };
                return Err(format!("根拠 {q} を参照先に含む要素が、仕様にありません（{hint}）"));
            }
            q
        }
    };
    let mut nodes: Vec<String> = vec![];
    for st in &starts {
        if g.has(st) {
            nodes.push(st.clone());
        } else if g.has(&format!("mon:{st}")) {
            nodes.push(format!("mon:{st}"));
        } else if let Some(ns) = names.get(st).filter(|ns| !ns.is_empty()) {
            nodes.extend(ns.iter().cloned());
        } else if g.has(&ctx_n(st)) {
            nodes.push(ctx_n(st));
        } else if st.contains('.') && g.has(&format!("el:{st}")) {
            nodes.push(format!("el:{st}"));
        }
    }
    if nodes.is_empty() {
        return Err(format!("起点 {origin} が、仕様にも変更要求にもありません"));
    }
    // 起点が要求なら、その要求が触れるコンテキストのコードにも及ぶ。
    // つながりにはしない（機能仕様を経由して着いた要求から、触れる先へ戻らないため）。
    for c in nodes.clone().iter().filter_map(|n| req_ctx.get(n)) {
        if g.has(&ctx_n(c)) && !nodes.contains(&ctx_n(c)) {
            nodes.push(ctx_n(c));
        }
    }

    // たどる。コンテキストからは、そのコンテキストのコードとテスト、そのコンテキストを見張る目標へだけ進み、ほかの要素へは広げない
    // （コンテキストを経由すると、ほぼすべてに届いてしまい、影響範囲の意味がなくなるため）。
    let mut seen: BTreeSet<String> = nodes.iter().cloned().collect();
    let mut queue: VecDeque<String> = nodes.into_iter().collect();
    while let Some(n) = queue.pop_front() {
        for m in g.edges.get(&n).into_iter().flatten() {
            if seen.contains(m) {
                continue;
            }
            if n.starts_with("ctx:") && !m.starts_with("code:") && !m.starts_with("mon:") {
                continue;
            }
            seen.insert(m.clone());
            queue.push_back(m.clone());
        }
    }

    let mut res = Impact { origin: starts, basis: matched, ..Default::default() };
    let mut reached: BTreeSet<String> = BTreeSet::new();
    for n in &seen {
        if n.starts_with("code:") {
            res.code.push(code_label.get(n).cloned().unwrap_or_default());
        } else if n.starts_with("test:") {
            res.tests.push(code_label.get(n).cloned().unwrap_or_default());
        } else if n.starts_with("mon:") {
            res.monitoring.push(mon_label.get(n).cloned().unwrap_or_default());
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
    res.monitoring.sort();

    // 影響ありの受入基準と、再実行するテスト（受入基準に結び付いたテスト）
    for f in &s.features {
        for a in &f.value.acceptance {
            if seen.contains(&a.id) {
                res.acceptance.push(a.id.clone());
            }
        }
    }
    res.acceptance.sort();
    res.acceptance.dedup();
    for f in facts {
        if f.kind == "trace" && f.predicate == "tested_by" && res.acceptance.binary_search(&f.subject).is_ok() {
            res.retests.push(Retest { acceptance: f.subject.clone(), test: f.str_value("test").to_string(), file: f.str_value("file").to_string() });
        }
    }
    res.retests.sort();
    res.retests.dedup();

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
    res.untraceable.sort();
    res.non_claims = vec!["影響範囲は予測ではなく、今の仕様と観測事実のつながりからたどった結果です".into(), "たどれない部分に、影響が無いとは言いません".into()];
    Ok(res)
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
        w(
            "spec/features/FEAT-0002.yaml",
            "format: sdh/feature@1\nid: FEAT-0002\ntitle: t\nrequirements:\n  - id: REQ-0002\n    ears: e\n    rationale: r\n    touches: { context: b }\nacceptance:\n  - { id: AC-0002-01, requirement: REQ-0002, given: g, when: w, then: t }\n",
        );
        w("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [x]\nkind: k\naffects: [Order]\nrationale: r\n");
        w("spec/strategic/quality.yaml", "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: s, relates_to: [REQ-0001] }\n  - { id: QLT-0002, statement: s, relates_to: [b] }\n");
        w("spec/operations.yaml", "format: sdh/operations@1\nitems:\n  - { id: OPS-0001, statement: s, relates_to: [Order] }\n  - { id: OPS-0002, statement: s }\n");
        let (s, _) = crate::spec::load(&root).unwrap();
        let ev = Evidence { origin: fact::ORIGIN_TELESCOPE.into(), source: "src/a/order.go:1".into(), ..Default::default() };
        let facts = vec![
            Fact::new("component", "structure", "src/a", "is_package", vmap! {"context" => "a"}, ev.clone()),
            Fact::new("trace", "verification", "AC-0001-01", "tested_by", vmap! {"test" => "TestX", "file" => "src/a/order_test.go"}, ev.clone()),
            Fact::new("trace", "verification", "AC-0001-01", "tested_by", vmap! {"test" => "TestY", "file" => "src/a/order_test.go"}, ev.clone()),
            Fact::new("trace", "verification", "AC-0002-01", "tested_by", vmap! {"test" => "TestZ", "file" => "src/b/b_test.go"}, ev.clone()),
            Fact::new("component", "structure", "src/b", "is_package", vmap! {"context" => "b"}, ev),
        ];
        let un = vec![Unobserved { what: "src/a/x.cob".into(), reason: "読めない".into() }, Unobserved { what: "zzz".into(), reason: "r".into() }];
        let r = compute(&s, &facts, &un, Origin::Id("CHG-0001")).unwrap();
        assert_eq!(r.origin, vec!["Order"]);
        assert_eq!(r.spec, vec!["AC-0001-01", "FEAT-0001", "REQ-0001", "a.Order", "コンテキスト a"]);
        assert_eq!(r.code, vec!["src/a（望遠鏡）"]);
        assert_eq!(r.tests, vec!["src/a/order_test.go"]);
        // 影響ありの受入基準と、それに結び付いたテストだけを、再実行するテストとして出す（影響の無い FEAT-0002 のテストは出さない）
        assert_eq!(r.acceptance, vec!["AC-0001-01"]);
        let rt = |t: &str| Retest { acceptance: "AC-0001-01".into(), test: t.into(), file: "src/a/order_test.go".into() };
        assert_eq!(r.retests, vec![rt("TestX"), rt("TestY")]);
        assert!(r.untested().is_empty());
        // テストの無い受入基準は、再実行するテストが無いものとして分かる
        let r2 = compute(&s, &facts[..1], &un, Origin::Id("CHG-0001")).unwrap();
        assert_eq!((r2.acceptance.clone(), r2.retests.len(), r2.untested()), (vec!["AC-0001-01".to_string()], 0, vec!["AC-0001-01".to_string()]));
        // 関わる要素（要求・集約）から目標に届く。関わらない目標（QLT-0002・OPS-0002）には届かない
        assert_eq!(r.monitoring, vec!["OPS-0001（運用の項目）", "QLT-0001（品質の目標）"]);
        // 目標を起点にすると、その目標だけ（目標から先へはたどらない）
        let m = compute(&s, &facts, &un, Origin::Id("OPS-0002")).unwrap();
        assert_eq!((m.spec.len(), m.monitoring), (0, vec!["OPS-0002（運用の項目）".to_string()]));
        assert_eq!(r.untraceable, vec!["src/a/x.cob（読めない）", "外部（視野外）"]);
        assert_eq!(compute(&s, &facts, &un, Origin::Id("NOPE")).unwrap_err(), "起点 NOPE が、仕様にも変更要求にもありません");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 根拠（basis）の参照先から引く。要求からは、受入基準・テストと、触れるコンテキストのコードへ進む。
    #[test]
    fn traces_from_basis() {
        let root = std::env::temp_dir().join(format!("sdh-impact-basis-{}", std::process::id()));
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
            "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n  - { name: b }\nrelations:\n  - id: REL-0001\n    upstream: a\n    downstream: b\n    pattern: customer-supplier\n    carries: [Money]\n    translations:\n      - id: TR-0001\n        value: Money\n        source: raw\n        from: { rounding: half_up }\n        to: { rounding: floor }\n        rationale: r\n        basis:\n          - { kind: contract, ref: 精算先との契約 第 5 条 }\n",
        );
        w(
            "spec/contexts/a/model.yaml",
            "format: sdh/model@1\ncontext: a\nvalue_objects:\n  - name: Money\naggregates:\n  - name: Order\n    invariants:\n      - id: INV-0001\n        statement: s\n        rationale: r\n        basis:\n          - { kind: law, ref: 消費税法 第 29 条 }\n          - { kind: internal-rule, ref: 経理規程 3.2 }\n      - { id: INV-0002, statement: s, rationale: r }\npolicies:\n  - id: POL-0001\n    name: P\n    statement: s\n    rationale: r\n    basis:\n      - { kind: standard, ref: JIS X 0401 }\n",
        );
        w(
            "spec/features/FEAT-0001.yaml",
            "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - id: REQ-0001-01\n    ears: e\n    rationale: r\n    basis:\n      - { kind: law, ref: 消費税法 第 30 条 }\n    touches: { context: a }\n  - { id: REQ-0001-02, ears: e, rationale: r }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }\n  - { id: AC-0001-02, requirement: REQ-0001-02, given: g, when: w, then: t }\n",
        );
        let (s, problems) = crate::spec::load(&root).unwrap();
        assert_eq!(problems, vec![], "根拠を書いた仕様が、形の検査を通りません");
        assert_eq!(crate::spec::validate(&s, "0.1.0"), vec![]);
        let ev = Evidence { origin: fact::ORIGIN_TELESCOPE.into(), source: "src/a/order.go:1".into(), ..Default::default() };
        let facts = vec![
            Fact::new("component", "structure", "src/a", "is_package", vmap! {"context" => "a"}, ev.clone()),
            Fact::new("component", "structure", "src/b", "is_package", vmap! {"context" => "b"}, ev.clone()),
            Fact::new("trace", "verification", "AC-0001-01", "tested_by", vmap! {"test" => "TestX", "file" => "src/a/order_test.go"}, ev.clone()),
            Fact::new("trace", "verification", "AC-0001-02", "tested_by", vmap! {"test" => "TestY", "file" => "src/a/other_test.go"}, ev),
        ];

        // 参照先の一部で引く：同じ法令の別の条を根拠にする要素が、まとめて起点になる。
        let r = compute(&s, &facts, &[], Origin::Basis("消費税法")).unwrap();
        assert_eq!(r.origin, vec!["INV-0001", "REQ-0001-01"]);
        assert_eq!(r.basis, vec!["INV-0001（law：消費税法 第 29 条）", "REQ-0001-01（law：消費税法 第 30 条）"]);
        // 根拠を書いていない REQ-0001-02 とその受入基準・テスト、機能仕様 FEAT-0001 には広げない。
        assert_eq!(r.spec, vec!["AC-0001-01", "INV-0001", "REQ-0001-01", "a.Order", "コンテキスト a"]);
        assert_eq!(r.code, vec!["src/a（望遠鏡）"]);
        assert_eq!(r.tests, vec!["src/a/order_test.go"]);

        // 変換の根拠から引く：関係と、下流のコンテキストのコードに及ぶ。
        let r = compute(&s, &facts, &[], Origin::Basis(" 精算先との契約 ")).unwrap();
        assert_eq!(r.origin, vec!["TR-0001"]);
        assert_eq!(r.basis, vec!["TR-0001（contract：精算先との契約 第 5 条）"]);
        assert_eq!(r.spec, vec!["REL-0001", "TR-0001", "コンテキスト b"]);
        assert_eq!(r.code, vec!["src/b（望遠鏡）"]);

        // 方針の根拠から引く。
        let r = compute(&s, &facts, &[], Origin::Basis("JIS X 0401")).unwrap();
        assert_eq!(r.origin, vec!["POL-0001"]);

        // ID から引いたときは、一致した根拠は空。要求を起点にしても、受入基準とテストに及ぶ。
        let r = compute(&s, &facts, &[], Origin::Id("REQ-0001-02")).unwrap();
        assert_eq!(r.basis, Vec::<String>::new());
        assert_eq!(r.spec, vec!["AC-0001-02", "REQ-0001-02"]);
        assert_eq!(r.tests, vec!["src/a/other_test.go"]);
        assert_eq!(r.code, Vec::<String>::new());

        // 一致する根拠が無いときは、書かれている参照先を添えて断る。
        assert_eq!(
            compute(&s, &facts, &[], Origin::Basis("個人情報保護法")).unwrap_err(),
            "根拠 個人情報保護法 を参照先に含む要素が、仕様にありません（仕様に書かれている参照先：JIS X 0401・消費税法 第 29 条・消費税法 第 30 条・精算先との契約 第 5 条・経理規程 3.2）"
        );
        assert_eq!(compute(&s, &facts, &[], Origin::Basis("  ")).unwrap_err(), "根拠の参照先が空です");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 根拠を 1 つも書いていない仕様では、そのことを伝えて断る。
    #[test]
    fn basis_absent() {
        let root = std::env::temp_dir().join(format!("sdh-impact-nobasis-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("spec")).unwrap();
        std::fs::write(root.join("spec/harness.yaml"), "format: sdh/harness@1\n").unwrap();
        let (s, _) = crate::spec::load(&root).unwrap();
        assert_eq!(
            compute(&s, &[], &[], Origin::Basis("消費税法")).unwrap_err(),
            "根拠 消費税法 を参照先に含む要素が、仕様にありません（仕様に根拠（basis）が 1 つも書かれていません）"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
