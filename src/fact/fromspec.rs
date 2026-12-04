//! 仕様から観測事実（出どころ：仕様）を作る。

use std::collections::BTreeMap;

use super::{Evidence, Fact, ORIGIN_SPEC, sort};
use crate::gojson::Value;
use crate::spec::{EventField, Pos, Spec};
use crate::vmap;
use crate::yaml::{self, Kind, Node};

/// 仕様から観測事実（出どころ：仕様）を作る。
pub fn from_spec(s: &Spec, observer: &str) -> Vec<Fact> {
    let mut b = Builder {
        s,
        observer,
        out: vec![],
    };
    b.context_map();
    b.models();
    b.flows();
    b.features();
    sort(&mut b.out);
    b.out
}

/// Go の nil と空のスライス・マップの違いを、YAML の木から決める。
/// Go の yaml.v3 は、項目が無いか null なら nil（JSON では null）、`[]`・`{}` と書けば空（JSON では [] ・{}）にする。
/// Rust の仕様の型では区別できないので、元の YAML の木で、項目が列（マップ）として書かれているかを見る。
fn parse_doc(bytes: &[u8]) -> Option<Node> {
    yaml::parse(&String::from_utf8_lossy(bytes)).ok().flatten()
}

/// マップの項目。
fn key<'a>(n: Option<&'a Node>, k: &str) -> Option<&'a Node> {
    n?.get(k)
}

/// 列の i 番目。
fn idx(n: Option<&Node>, i: usize) -> Option<&Node> {
    let n = n?;
    if n.kind != Kind::Seq {
        return None;
    }
    n.content.get(i)
}

fn written_as(n: Option<&Node>, kind: Kind) -> bool {
    n.is_some_and(|n| n.kind == kind)
}

/// 文字列のスライス。空で、YAML に列として書かれていなければ null。
fn strs_or_null(xs: &[String], n: Option<&Node>) -> Value {
    if xs.is_empty() && !written_as(n, Kind::Seq) {
        Value::Null
    } else {
        Value::strs(xs)
    }
}

/// 文字列のマップ。空で、YAML にマップとして書かれていなければ null。
fn map_or_null(m: &BTreeMap<String, String>, n: Option<&Node>) -> Value {
    if m.is_empty() && !written_as(n, Kind::Map) {
        Value::Null
    } else {
        Value::map(m.iter().map(|(k, v)| (k.clone(), Value::str(v))))
    }
}

struct Builder<'a> {
    s: &'a Spec,
    observer: &'a str,
    out: Vec<Fact>,
}

impl Builder<'_> {
    fn add(
        &mut self,
        kind: &str,
        axis: &str,
        subject: &str,
        predicate: &str,
        value: Value,
        pos: Pos,
    ) {
        self.out.push(Fact::new(
            kind,
            axis,
            subject,
            predicate,
            value,
            Evidence {
                origin: ORIGIN_SPEC.into(),
                source: pos.to_string(),
                digest: String::new(),
                observer: self.observer.into(),
            },
        ));
    }

    fn id_pos(&self, id: &str, file: &str) -> Pos {
        match self.s.id_pos.get(id) {
            Some(p) => p.clone(),
            None => Pos {
                file: file.into(),
                line: 0,
            },
        }
    }

    fn name_pos(&self, kind: &str, name: &str, file: &str) -> Pos {
        if let Some(p) = self.s.name_pos.get(&format!("{kind}:{name}@{file}")) {
            return p.clone();
        }
        if let Some(p) = self.s.name_pos.get(&format!("{kind}:{name}")) {
            return p.clone();
        }
        Pos {
            file: file.into(),
            line: 0,
        }
    }

    fn context_map(&mut self) {
        let Some(cm) = &self.s.context_map else {
            return;
        };
        for c in &cm.value.contexts {
            let mut kv = vec![("status".to_string(), Value::str(&c.status))];
            if !c.role.is_empty() {
                kv.push(("role".into(), Value::str(&c.role)));
            }
            if !c.layers.is_empty() {
                kv.push(("layers".into(), Value::strs(&c.layers)));
            }
            kv.push(("context".into(), Value::str(&c.name)));
            let p = self.name_pos("context", &c.name, &cm.path);
            self.add(
                "component",
                "context",
                &c.name,
                "is_context",
                Value::map(kv),
                p,
            );
        }
        let top = parse_doc(&cm.bytes);
        let rel_nodes = key(top.as_ref(), "relations");
        for (ri, r) in cm.value.relations.iter().enumerate() {
            let rn = idx(rel_nodes, ri);
            let p = self.id_pos(&r.id, &cm.path);
            let v = vmap! {
                "target" => r.upstream, "relation" => r.id, "pattern" => r.pattern, "carries" => strs_or_null(&r.carries, key(rn, "carries")),
                "from_context" => r.downstream, "to_context" => r.upstream,
            };
            self.add("relation", "context", &r.downstream, "depends_on", v, p);
            for (ti, t) in r.translations.iter().enumerate() {
                let tn = idx(key(rn, "translations"), ti);
                let v = vmap! {
                    "relation" => r.id, "value" => t.value, "source" => t.source, "from" => map_or_null(&t.from, key(tn, "from")), "to" => map_or_null(&t.to, key(tn, "to")),
                };
                let p = self.id_pos(&t.id, &cm.path);
                self.add("translation", "value", &t.id, "translates", v, p);
            }
        }
    }

    fn models(&mut self) {
        for m in &self.s.models {
            let ctx = &m.value.context;
            let top = parse_doc(&m.bytes);
            for vo in &m.value.value_objects {
                if !vo.convention.is_empty() {
                    let p = self.name_pos("value_object", &vo.name, &m.path);
                    self.add(
                        "convention",
                        "value",
                        &format!("{ctx}.{}", vo.name),
                        "has_convention",
                        map_or_null(&vo.convention, None),
                        p,
                    );
                }
            }
            for (ai, a) in m.value.aggregates.iter().enumerate() {
                let an = idx(key(top.as_ref(), "aggregates"), ai);
                let subj = format!("{ctx}.{}", a.name);
                let ap = self.name_pos("aggregate", &a.name, &m.path);
                self.add(
                    "component",
                    "model",
                    &subj,
                    "is_aggregate",
                    vmap! {"root" => a.root, "context" => *ctx},
                    ap.clone(),
                );
                if !a.states.is_empty() {
                    self.add(
                        "state",
                        "model",
                        &subj,
                        "has_states",
                        Value::strs(&a.states),
                        ap.clone(),
                    );
                }
                for inv in &a.invariants {
                    let p = self.id_pos(&inv.id, &m.path);
                    self.add(
                        "contract",
                        "model",
                        &subj,
                        "has_invariant",
                        vmap! {"id" => inv.id, "statement" => inv.statement, "context" => *ctx},
                        p,
                    );
                }
                // 終端の状態は、書いたときだけ観測事実にする（書いていない仕様の観測事実を変えないため）
                if !a.terminal.is_empty() {
                    let tp = key(an, "terminal").map_or(ap.clone(), |n| Pos {
                        file: m.path.clone(),
                        line: n.line,
                    });
                    self.add(
                        "state",
                        "model",
                        &subj,
                        "has_terminal_states",
                        Value::strs(&a.terminal),
                        tp,
                    );
                }
                for (ci, c) in a.commands.iter().enumerate() {
                    let cn = idx(key(an, "commands"), ci);
                    let en = key(cn, "emits");
                    self.add("capability", "model", &subj, "has_command", vmap! {"name" => c.name, "emits" => strs_or_null(&c.emits, en), "context" => *ctx}, ap.clone());
                    // 遷移は、遷移元ごとに 1 つの観測事実にする。has_command には足さない（遷移を書いていない仕様の観測事実の ID を変えないため）
                    if c.to.is_empty() {
                        continue;
                    }
                    let cp = cn.map_or(ap.clone(), |n| Pos {
                        file: m.path.clone(),
                        line: n.line,
                    });
                    for from in &c.from {
                        self.add(
                            "state",
                            "model",
                            &subj,
                            "has_transition",
                            vmap! {"command" => c.name, "from" => *from, "to" => c.to, "context" => *ctx},
                            cp.clone(),
                        );
                    }
                }
            }
            for e in &m.value.events {
                let v = vmap! {"version" => e.version, "published" => e.published, "context" => *ctx, "fields" => field_list(&e.fields)};
                let p = self.name_pos("event", &e.name, &m.path);
                self.add(
                    "capability",
                    "contract",
                    &format!("{ctx}.{}", e.name),
                    "is_event",
                    v,
                    p,
                );
            }
            for (pi, p) in m.value.policies.iter().enumerate() {
                let on = key(idx(key(top.as_ref(), "policies"), pi), "order");
                let mut kv = vec![
                    ("id".to_string(), Value::str(&p.id)),
                    ("name".into(), Value::str(&p.name)),
                    ("context".into(), Value::str(ctx)),
                ];
                if let Some(o) = &p.order {
                    kv.push(("before".into(), strs_or_null(&o.before, key(on, "before"))));
                    kv.push(("after".into(), strs_or_null(&o.after, key(on, "after"))));
                }
                let pos = self.id_pos(&p.id, &m.path);
                self.add(
                    "contract",
                    "model",
                    &format!("{ctx}.{}", p.name),
                    "is_policy",
                    Value::map(kv),
                    pos,
                );
            }
        }
    }

    fn flows(&mut self) {
        for f in &self.s.flows {
            // make([]…, 0, n) なので、手順が無くても空の配列になる
            let steps: Vec<Value> = f
                .value
                .steps
                .iter()
                .map(|st| vmap! {"context" => st.context, "via" => st.via})
                .collect();
            let p = self.id_pos(&f.value.id, &f.path);
            self.add(
                "runtime",
                "flow",
                &f.value.id,
                "carries_through",
                vmap! {"value" => f.value.carries, "steps" => Value::Arr(steps)},
                p,
            );
            for e in &f.value.end_to_end {
                let p = self.id_pos(&e.id, &f.path);
                self.add(
                    "contract",
                    "flow",
                    &f.value.id,
                    "promises",
                    vmap! {"id" => e.id, "tolerance" => e.tolerance},
                    p,
                );
            }
        }
    }

    fn features(&mut self) {
        for f in &self.s.features {
            for a in &f.value.acceptance {
                let p = self.id_pos(&a.id, &f.path);
                self.add(
                    "trace",
                    "spec",
                    &a.id,
                    "accepts",
                    vmap! {"requirement" => a.requirement, "feature" => f.value.id},
                    p,
                );
            }
        }
    }
}

/// make([]string, 0, n) なので、空でも空の配列になる。
fn field_list(fs: &[EventField]) -> Value {
    Value::Arr(
        fs.iter()
            .map(|f| Value::str(format!("{}:{}", f.name, f.r#type)))
            .collect(),
    )
}
