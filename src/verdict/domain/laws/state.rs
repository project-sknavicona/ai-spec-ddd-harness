//! 状態の遷移の法則：STATE-UNDECLARED・STATE-UNREACHABLE・STATE-DEAD-END。
//! 仕様の観測事実から集約ごとの遷移を集めて判定する。コードの中の遷移とは照合しない。

use std::collections::{BTreeMap, BTreeSet};

use crate::foundation::domain::json::JsonValue;
use crate::observation::domain::fact::{Fact, FactKind, Origin};
use crate::observation::domain::unobserved::Unobserved;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// 集約 1 つの、状態と遷移の宣言。
#[derive(Default)]
struct StateMachine<'a> {
    /// 状態の宣言。最初の状態が、始めの状態
    declared: Option<&'a Fact>,
    transitions: Vec<&'a Fact>,
    /// 終端の状態の宣言
    terminal: Option<&'a Fact>,
}

impl<'a> StateMachine<'a> {
    fn states(&self) -> Vec<&'a str> {
        names(self.declared)
    }

    fn terminal_states(&self) -> Vec<&'a str> {
        names(self.terminal)
    }

    /// 遷移か終端の状態を書いてあるか。どちらも無ければ、到達と終端は判定できない。
    fn has_graph(&self) -> bool {
        !self.transitions.is_empty() || self.terminal.is_some()
    }
}

/// 観測事実の値に並ぶ、状態の名前。
fn names(fact: Option<&Fact>) -> Vec<&str> {
    fact.and_then(|f| f.value().as_array()).unwrap_or_default().iter().filter_map(JsonValue::as_str).collect()
}

/// 仕様の観測事実から、集約（主語）ごとの宣言を集める。目視が見つけた遷移は使わない。
fn machines(input: &JudgeInput) -> BTreeMap<&str, StateMachine<'_>> {
    let mut out: BTreeMap<&str, StateMachine> = BTreeMap::new();
    for fact in input.observed.facts.iter().filter(|f| f.kind() == FactKind::State && f.origin() == Origin::Spec) {
        let machine = out.entry(fact.subject()).or_default();
        match fact.predicate() {
            "has_states" => machine.declared = Some(fact),
            "has_transition" => machine.transitions.push(fact),
            "has_terminal_states" => machine.terminal = Some(fact),
            _ => {}
        }
    }
    out
}

/// 観測事実を根拠にした指摘。位置は、根拠の出典から重複を除いたもの。
fn finding<'a>(law: &str, message: String, question: &str, facts: impl IntoIterator<Item = &'a Fact>) -> Finding {
    let facts: Vec<&Fact> = facts.into_iter().collect();
    let mut seen = BTreeSet::new();
    let trace = facts.iter().map(|f| f.source()).filter(|at| seen.insert(*at));
    Finding { facts: facts.iter().map(|f| f.id().clone()).collect(), ..Finding::error(law, message, question).at(trace) }
}

/// 遷移を書いていない集約を、未観測として出す。状態が 1 つ以下なら、判定する遷移が無いので出さない。
fn without_transitions(subject: &str, machine: &StateMachine) -> Option<Unobserved> {
    let what = || format!("{subject} の状態の遷移（STATE-UNREACHABLE・STATE-DEAD-END）");
    (!machine.has_graph() && machine.states().len() > 1).then(|| Unobserved::new(what(), "遷移（commands の from・to）が書かれていない"))
}

/// STATE-UNDECLARED：遷移と終端の状態が、宣言した状態だけを指しているか。
pub fn undeclared(input: &JudgeInput) -> LawOutcome {
    let mut findings = vec![];
    for (subject, machine) in machines(input) {
        let states = machine.states();
        let mut undeclared = |what: String, fact| {
            let message = format!("集約 {subject} の{what} は、states に宣言されていません");
            let question = "この状態は、名前を変えたか、削除しましたか。states に追加しますか、それとも遷移のほうを直しますか";
            findings.push(finding("STATE-UNDECLARED", message, question, [fact].into_iter().chain(machine.declared)));
        };
        for transition in &machine.transitions {
            for (key, side) in [("from", "遷移元"), ("to", "遷移先")] {
                let state = transition.text(key);
                if !states.contains(&state) {
                    undeclared(format!("操作 {} の{side} {state}", transition.text("command")), *transition);
                }
            }
        }
        if let Some(terminal) = machine.terminal {
            for state in names(Some(terminal)).into_iter().filter(|s| !states.contains(s)) {
                undeclared(format!("終端の状態 {state}"), terminal);
            }
        }
    }
    LawOutcome { findings, ..Default::default() }
}

/// STATE-UNREACHABLE：始めの状態から、遷移をたどって到達できない状態が無いか。
pub fn unreachable(input: &JudgeInput) -> LawOutcome {
    let mut out = LawOutcome::default();
    for (subject, machine) in machines(input) {
        out.unobserved.extend(without_transitions(subject, &machine));
        let states = machine.states();
        let (Some(declared), Some(first)) = (machine.declared, states.first().filter(|_| machine.has_graph())) else { continue };
        let reached = reachable(first, &machine.transitions);
        for state in states.iter().filter(|s| !reached.contains(*s)) {
            // その状態へ入る遷移も根拠にする（遷移元のほうに到達できない場合がある）
            let incoming = machine.transitions.iter().copied().filter(|t| t.text("to") == *state);
            let message = format!("集約 {subject} の状態 {state} に、最初の状態 {first} から遷移をたどって到達できません");
            let question = "この状態には、どの状態から、どの操作で移りますか。使わない状態なら、states から削除しますか";
            out.findings.push(finding("STATE-UNREACHABLE", message, question, [declared].into_iter().chain(incoming)));
        }
    }
    out
}

fn reachable<'a>(first: &'a str, transitions: &[&'a Fact]) -> BTreeSet<&'a str> {
    let mut reached = BTreeSet::from([first]);
    let mut next = vec![first];
    while let Some(state) = next.pop() {
        next.extend(transitions.iter().filter(|t| t.text("from") == state).map(|t| t.text("to")).filter(|to| reached.insert(to)));
    }
    reached
}

/// STATE-DEAD-END：終端でないのに出る遷移の無い状態と、終端なのに出る遷移のある状態が無いか。
pub fn dead_end(input: &JudgeInput) -> LawOutcome {
    const QUESTION: &str = "この状態で業務は終わりますか。終わるなら terminal に書きますか。終わらないなら、次にどの状態へ、どの操作で移りますか";
    let mut out = LawOutcome::default();
    for (subject, machine) in machines(input) {
        out.unobserved.extend(without_transitions(subject, &machine));
        let Some(declared) = machine.declared.filter(|_| machine.has_graph()) else { continue };
        let terminal = machine.terminal_states();
        for state in machine.states() {
            let exits: Vec<&Fact> = machine.transitions.iter().copied().filter(|t| t.text("from") == state).collect();
            let mut found = |message: String, fact| {
                let message = format!("集約 {subject} の状態 {state} {message}");
                out.findings.push(finding("STATE-DEAD-END", message, QUESTION, [fact].into_iter().chain(machine.terminal)));
            };
            if terminal.contains(&state) {
                for exit in exits {
                    let (command, to) = (exit.text("command"), exit.text("to"));
                    found(format!("は終端（terminal）と書かれていますが、操作 {command} で {to} へ移る遷移があります"), exit);
                }
            } else if exits.is_empty() {
                found("から出る遷移がありません（終端の状態 terminal にも書かれていません）".into(), declared);
            }
        }
    }
    out
}
