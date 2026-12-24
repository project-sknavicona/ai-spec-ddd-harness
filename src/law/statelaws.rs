//! 状態の遷移の法則：STATE-UNDECLARED・STATE-UNREACHABLE・STATE-DEAD-END。
//! 仕様の観測事実（has_states・has_transition・has_terminal_states）を読み、集約ごとの遷移のグラフを判定する。
//! 有限のグラフの判定なので、同じ仕様なら必ず同じ結果になる。コードの中の遷移とは照合しない。

use std::collections::{BTreeMap, BTreeSet};

use super::{Input, Law, Result, str_of};
use crate::fact::{Fact, ORIGIN_SPEC};
use crate::gojson::Value;
use crate::report::{self, Finding, Unobserved};

/// 集約 1 つの、状態と遷移の宣言。
#[derive(Default)]
struct Machine<'a> {
    /// has_states の観測事実（states を書いていなければ無い）
    states_fact: Option<&'a Fact>,
    /// 書かれた順の状態。先頭が最初の状態。
    states: Vec<&'a str>,
    /// 遷移（has_transition）。観測事実の並びの順。
    transitions: Vec<&'a Fact>,
    terminal_fact: Option<&'a Fact>,
    terminal: Vec<&'a str>,
}

impl Machine<'_> {
    /// 遷移か終端の状態を 1 つでも書いていれば、グラフを判定する。
    fn declared(&self) -> bool {
        !self.transitions.is_empty() || self.terminal_fact.is_some()
    }

    fn has_state(&self, name: &str) -> bool {
        self.states.contains(&name)
    }
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_arr()
        .map(|xs| xs.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// 仕様の観測事実から、集約（主語）ごとの宣言を集める。主語の順に並ぶ。
fn machines(facts: &[Fact]) -> BTreeMap<&str, Machine<'_>> {
    let mut out: BTreeMap<&str, Machine> = BTreeMap::new();
    for f in facts {
        if f.kind != "state" || f.content.evidence.origin != ORIGIN_SPEC {
            continue;
        }
        let m = out.entry(f.subject.as_str()).or_default();
        match f.predicate.as_str() {
            "has_states" => {
                m.states = strs(&f.content.value);
                m.states_fact = Some(f);
            }
            "has_transition" => m.transitions.push(f),
            "has_terminal_states" => {
                m.terminal = strs(&f.content.value);
                m.terminal_fact = Some(f);
            }
            _ => {}
        }
    }
    out
}

fn finding(law: &str, message: String, question: &str, facts: &[&Fact]) -> Finding {
    let mut trace: Vec<String> = vec![];
    for f in facts {
        if !trace.contains(&f.content.evidence.source) {
            trace.push(f.content.evidence.source.clone());
        }
    }
    Finding {
        law: law.into(),
        gap: report::GAP_SPEC.into(),
        severity: report::SEVERITY_ERROR.into(),
        degree: 1.0,
        strength: report::STRENGTH_VERIFIED.into(),
        message,
        question: question.into(),
        facts: facts.iter().map(|f| f.id.clone()).collect(),
        trace,
        ..Default::default()
    }
}

/// 遷移を書いていない集約を、未観測として出す。状態が 1 つ以下の集約は、判定するグラフが無いので出さない。
fn undeclared_unobserved(subject: &str, m: &Machine, res: &mut Result) {
    if m.declared() || m.states.len() < 2 {
        return;
    }
    res.unobserved.push(Unobserved {
        what: format!("{subject} の状態の遷移（STATE-UNREACHABLE・STATE-DEAD-END）"),
        reason: "遷移（commands の from・to）が書かれていない".into(),
    });
}

// ---- STATE-UNDECLARED ----

pub(super) struct StateUndeclared;

impl Law for StateUndeclared {
    fn id(&self) -> &str {
        "STATE-UNDECLARED"
    }

    /// 遷移と終端の状態が、states に宣言した状態だけを指しているかを見る。
    fn check(&self, input: &Input) -> Result {
        const Q: &str = "この状態は、名前を変えたか、削除しましたか。states に追加しますか、それとも遷移のほうを直しますか";
        let mut res = Result::default();
        for (subject, m) in machines(input.facts) {
            for t in &m.transitions {
                for (key, label) in [("from", "遷移元"), ("to", "遷移先")] {
                    let name = str_of(t, key);
                    if m.has_state(name) {
                        continue;
                    }
                    let mut facts = vec![*t];
                    facts.extend(m.states_fact);
                    res.findings.push(finding(
                        "STATE-UNDECLARED",
                        format!(
                            "集約 {subject} の操作 {} の{label} {name} は、states に宣言されていません",
                            str_of(t, "command")
                        ),
                        Q,
                        &facts,
                    ));
                }
            }
            if let Some(tf) = m.terminal_fact {
                for name in &m.terminal {
                    if m.has_state(name) {
                        continue;
                    }
                    let mut facts = vec![tf];
                    facts.extend(m.states_fact);
                    res.findings.push(finding(
                        "STATE-UNDECLARED",
                        format!(
                            "集約 {subject} の終端の状態 {name} は、states に宣言されていません"
                        ),
                        Q,
                        &facts,
                    ));
                }
            }
        }
        res
    }
}

// ---- STATE-UNREACHABLE ----

pub(super) struct StateUnreachable;

impl Law for StateUnreachable {
    fn id(&self) -> &str {
        "STATE-UNREACHABLE"
    }

    /// 最初の状態（states の先頭）から、遷移をたどって着けない状態が無いかを見る。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        for (subject, m) in machines(input.facts) {
            undeclared_unobserved(subject, &m, &mut res);
            let (Some(sf), Some(first)) = (m.states_fact, m.states.first().copied()) else {
                continue;
            };
            if !m.declared() {
                continue;
            }
            let mut reached: BTreeSet<&str> = BTreeSet::from([first]);
            let mut queue = vec![first];
            while let Some(cur) = queue.pop() {
                for t in &m.transitions {
                    let to = str_of(t, "to");
                    if str_of(t, "from") == cur && reached.insert(to) {
                        queue.push(to);
                    }
                }
            }
            for s in &m.states {
                if reached.contains(s) {
                    continue;
                }
                // その状態へ入る遷移があれば、根拠に含める（遷移元のほうが着けない場合）
                let mut facts = vec![sf];
                facts.extend(m.transitions.iter().filter(|t| str_of(t, "to") == *s));
                res.findings.push(finding(
                    "STATE-UNREACHABLE",
                    format!("集約 {subject} の状態 {s} に、最初の状態 {first} から遷移をたどって到達できません"),
                    "この状態には、どの状態から、どの操作で移りますか。使わない状態なら、states から削除しますか",
                    &facts,
                ));
            }
        }
        res
    }
}

// ---- STATE-DEAD-END ----

pub(super) struct StateDeadEnd;

impl Law for StateDeadEnd {
    fn id(&self) -> &str {
        "STATE-DEAD-END"
    }

    /// 終端（terminal）でない状態から出る遷移があるか、終端と書いた状態から遷移が出ていないかを見る。
    fn check(&self, input: &Input) -> Result {
        const Q: &str = "この状態で業務は終わりますか。終わるなら terminal に書きますか。終わらないなら、次にどの状態へ、どの操作で移りますか";
        let mut res = Result::default();
        for (subject, m) in machines(input.facts) {
            undeclared_unobserved(subject, &m, &mut res);
            let Some(sf) = m.states_fact else { continue };
            if !m.declared() {
                continue;
            }
            for s in &m.states {
                let exits: Vec<&Fact> = m
                    .transitions
                    .iter()
                    .copied()
                    .filter(|t| str_of(t, "from") == *s)
                    .collect();
                let is_terminal = m.terminal.contains(s);
                if exits.is_empty() && !is_terminal {
                    let mut facts = vec![sf];
                    facts.extend(m.terminal_fact);
                    res.findings.push(finding(
                        "STATE-DEAD-END",
                        format!("集約 {subject} の状態 {s} から出る遷移がありません（終端の状態 terminal にも書かれていません）"),
                        Q,
                        &facts,
                    ));
                }
                if is_terminal {
                    for t in exits {
                        let mut facts = vec![t];
                        facts.extend(m.terminal_fact);
                        res.findings.push(finding(
                            "STATE-DEAD-END",
                            format!(
                                "集約 {subject} の状態 {s} は終端（terminal）と書かれていますが、操作 {} で {} へ移る遷移があります",
                                str_of(t, "command"),
                                str_of(t, "to")
                            ),
                            Q,
                            &facts,
                        ));
                    }
                }
            }
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fact::Evidence;
    use crate::vmap;

    fn fact(predicate: &str, value: Value, line: usize) -> Fact {
        Fact::new(
            "state",
            "model",
            "ordering.Order",
            predicate,
            value,
            Evidence {
                origin: ORIGIN_SPEC.into(),
                source: format!("spec/contexts/ordering/model.yaml:{line}"),
                digest: String::new(),
                observer: "sdh-spec@test".into(),
            },
        )
    }

    fn names(xs: &[&str]) -> Value {
        Value::Arr(xs.iter().map(|x| Value::str(*x)).collect())
    }

    fn states(xs: &[&str]) -> Fact {
        fact("has_states", names(xs), 5)
    }

    fn terminal(xs: &[&str]) -> Fact {
        fact("has_terminal_states", names(xs), 6)
    }

    fn tr(command: &str, from: &str, to: &str) -> Fact {
        fact(
            "has_transition",
            vmap! {"command" => command, "from" => from, "to" => to, "context" => "ordering"},
            10,
        )
    }

    fn run(law: &dyn Law, facts: &[Fact]) -> Result {
        let spec = crate::spec::Spec {
            root: Default::default(),
            harness: None,
            field: None,
            context_map: None,
            glossary: None,
            quality: None,
            operations: None,
            models: vec![],
            flows: vec![],
            features: vec![],
            laws: None,
            polestars: None,
            changes: vec![],
            observations: vec![],
            stories: vec![],
            decisions: vec![],
            snapshots: Default::default(),
            published: Default::default(),
            refresh_workflow: None,
            unchecked: vec![],
            id_pos: Default::default(),
            id_all: Default::default(),
            name_pos: Default::default(),
        };
        law.check(&Input {
            spec: &spec,
            base: None,
            facts,
            problems: &[],
            tests_read: false,
            visual: &[],
            signoffs: &[],
        })
    }

    fn messages(r: &Result) -> Vec<&str> {
        r.findings.iter().map(|f| f.message.as_str()).collect()
    }

    /// 通る例：draft → confirmed → cancelled、draft → cancelled。cancelled が終端。
    fn good() -> Vec<Fact> {
        vec![
            states(&["draft", "confirmed", "cancelled"]),
            terminal(&["cancelled"]),
            tr("confirm", "draft", "confirmed"),
            tr("cancel", "draft", "cancelled"),
            tr("cancel", "confirmed", "cancelled"),
        ]
    }

    #[test]
    fn consistent_graph_has_no_findings() {
        for law in [
            &StateUndeclared as &dyn Law,
            &StateUnreachable,
            &StateDeadEnd,
        ] {
            let r = run(law, &good());
            assert_eq!(r, Result::default(), "{}", law.id());
        }
    }

    #[test]
    fn no_transitions_is_unobserved_not_a_finding() {
        let facts = vec![states(&["draft", "confirmed"])];
        assert_eq!(run(&StateUndeclared, &facts), Result::default());
        for law in [&StateUnreachable as &dyn Law, &StateDeadEnd] {
            let r = run(law, &facts);
            assert!(r.findings.is_empty(), "{}", law.id());
            assert_eq!(r.unobserved.len(), 1, "{}", law.id());
            assert!(
                r.unobserved[0]
                    .what
                    .starts_with("ordering.Order の状態の遷移")
            );
        }
        // 状態が 1 つだけなら、判定するグラフが無いので未観測にもしない
        let one = vec![states(&["registered"])];
        assert_eq!(run(&StateUnreachable, &one), Result::default());
        assert_eq!(run(&StateDeadEnd, &one), Result::default());
    }

    #[test]
    fn undeclared_state_in_transition_and_terminal() {
        let facts = vec![
            states(&["draft", "confirmed"]),
            terminal(&["closed"]),
            tr("confirm", "draft", "confirmd"),
            tr("reopen", "shipped", "draft"),
        ];
        let r = run(&StateUndeclared, &facts);
        assert_eq!(
            messages(&r),
            vec![
                "集約 ordering.Order の操作 confirm の遷移先 confirmd は、states に宣言されていません",
                "集約 ordering.Order の操作 reopen の遷移元 shipped は、states に宣言されていません",
                "集約 ordering.Order の終端の状態 closed は、states に宣言されていません",
            ]
        );
        assert!(
            r.findings
                .iter()
                .all(|f| f.severity == report::SEVERITY_ERROR)
        );
        assert_eq!(
            r.findings[0].trace,
            vec![
                "spec/contexts/ordering/model.yaml:10",
                "spec/contexts/ordering/model.yaml:5"
            ]
        );
    }

    #[test]
    fn transitions_without_states_are_undeclared() {
        let r = run(&StateUndeclared, &[tr("confirm", "draft", "confirmed")]);
        assert_eq!(r.findings.len(), 2);
    }

    #[test]
    fn unreachable_state() {
        // cancelled へ入る遷移が無い。archived へは、着けない cancelled からしか入れない
        let facts = vec![
            states(&["draft", "confirmed", "cancelled", "archived"]),
            terminal(&["confirmed", "archived"]),
            tr("confirm", "draft", "confirmed"),
            tr("archive", "cancelled", "archived"),
        ];
        let r = run(&StateUnreachable, &facts);
        assert_eq!(
            messages(&r),
            vec![
                "集約 ordering.Order の状態 cancelled に、最初の状態 draft から遷移をたどって到達できません",
                "集約 ordering.Order の状態 archived に、最初の状態 draft から遷移をたどって到達できません",
            ]
        );
        assert_eq!(r.findings[0].facts.len(), 1);
        assert_eq!(r.findings[1].facts.len(), 2, "入る遷移を根拠に含める");
    }

    #[test]
    fn cycle_is_reachable() {
        let facts = vec![
            states(&["open", "suspended"]),
            tr("suspend", "open", "suspended"),
            tr("resume", "suspended", "open"),
        ];
        assert_eq!(run(&StateUnreachable, &facts), Result::default());
        assert_eq!(run(&StateDeadEnd, &facts), Result::default());
    }

    #[test]
    fn dead_end_state() {
        let facts = vec![
            states(&["draft", "confirmed", "cancelled"]),
            terminal(&["cancelled"]),
            tr("confirm", "draft", "confirmed"),
            tr("cancel", "draft", "cancelled"),
        ];
        let r = run(&StateDeadEnd, &facts);
        assert_eq!(
            messages(&r),
            vec![
                "集約 ordering.Order の状態 confirmed から出る遷移がありません（終端の状態 terminal にも書かれていません）"
            ]
        );
    }

    #[test]
    fn dead_end_without_terminal_declaration() {
        // terminal を書かなければ、出口の無い状態はすべて指摘になる
        let facts = vec![
            states(&["draft", "confirmed"]),
            tr("confirm", "draft", "confirmed"),
        ];
        assert_eq!(run(&StateDeadEnd, &facts).findings.len(), 1);
    }

    #[test]
    fn terminal_state_with_exit() {
        let mut facts = good();
        facts.push(tr("reopen", "cancelled", "draft"));
        let r = run(&StateDeadEnd, &facts);
        assert_eq!(
            messages(&r),
            vec![
                "集約 ordering.Order の状態 cancelled は終端（terminal）と書かれていますが、操作 reopen で draft へ移る遷移があります"
            ]
        );
    }

    #[test]
    fn visual_facts_are_not_read() {
        // 目視の観測事実（コードの中の遷移）は、仕様の宣言として扱わない
        let mut f = tr("confirm", "draft", "nowhere");
        f.content.evidence.origin = crate::fact::ORIGIN_VISUAL.into();
        let facts = vec![states(&["draft", "confirmed"]), f];
        assert_eq!(run(&StateUndeclared, &facts), Result::default());
    }
}
