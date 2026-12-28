//! 環境契約の法則：ENV-ASSUMPTION・ENV-DECLARED。状態の決め方は [`environment_state`](crate::verdict::domain::environment_state) にある。

use std::collections::{BTreeMap, BTreeSet};

use crate::attestation::domain::environment_record::path_of;
use crate::foundation::domain::json::JsonValue;
use crate::observation::domain::fact::{Fact, FactKind, Origin};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::environment::{BY_MANUAL, BY_TEST, EnvironmentContract, one_line};
use crate::verdict::domain::environment_state::{AssumptionState, EnvironmentState, environment_states};
use crate::verdict::domain::finding::{Finding, Strength};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// プロセスを起動する Go のパッケージ。
const GO_PROCESS: &str = "os/exec";
/// プロセスの起動を表す述語。Go のほかの言語のコード解析と、目視が使う。
const RUNS_PROCESS: &str = "runs_process";
/// プログラムではないので、プロセスの起動を調べない言語。
const NOT_PROGRAM: &str = "cedar";

/// ENV-ASSUMPTION：環境ごとに、前提が崩れていないか。崩れている以外の、成り立っていると言えないものは未観測にする。
pub fn assumption(input: &JudgeInput) -> LawOutcome {
    let mut out = LawOutcome::default();
    let states = environment_states(&input.spec, &input.environments, input.today.as_deref());
    for state in &states {
        match state.state {
            AssumptionState::Held => {}
            AssumptionState::Broken => out.findings.push(broken(input, state)),
            _ => out.unobserved.push(Unobserved::new(format!("前提 {}（環境 {}）", state.contract.id, state.environment), &state.reason)),
        }
    }
    let unchecked = states.iter().filter(|s| s.age_unchecked).count();
    if unchecked > 0 {
        let reason = "今日の日付（--today）が渡されていないので、確認した結果が古いかを確認していない";
        out.unobserved.push(Unobserved::new(format!("前提の古さ（{unchecked} 件）"), reason));
    }
    out
}

/// 確認した時刻は入れない。入れると、確認し直すたびに、基点に無い新しい指摘に見える。
fn broken(input: &JudgeInput, state: &EnvironmentState) -> Finding {
    let EnvironmentState { contract, environment, .. } = state;
    let message = format!(
        "環境 {environment} で、前提 {} が崩れています：{}（使う場面：{}。崩れたときに起きること：{}）",
        contract.id,
        one_line(&contract.statement),
        contract.scenes(),
        one_line(&contract.breaks)
    );
    let file = input.spec.field.as_ref().map_or("", |f| &f.path);
    let at = [input.spec.position_of_id(&contract.id, file).to_string(), path_of(environment)];
    Finding::error("ENV-ASSUMPTION", message, how_to_fix(contract, environment)).at(at)
}

fn how_to_fix(contract: &EnvironmentContract, environment: &str) -> String {
    let id = &contract.id;
    let fix = match contract.method() {
        BY_TEST => format!("sdh env attest --environment {environment} で確認し直しますか"),
        BY_MANUAL => format!("手作業で確認し直し、sdh env attest --environment {environment} --manual {id}=pass で残しますか"),
        _ => "検証の手段（verify）をテストか手作業にして確認し直すか、前提の文を書き直しますか".into(),
    };
    format!("環境の挙動が変わりましたか。影響する所を sdh impact {id} で調べて直した後、{fix}")
}

/// ENV-DECLARED：プロセスを起動するコンテキストに、動作で使う環境契約があるか。どのコマンドかは読めないので、1 つでもあればよい。
pub fn declared(input: &JudgeInput) -> LawOutcome {
    let contracts = input.spec.environment_contracts();
    let is_declared = |context: &str| contracts.iter().any(|c| c.is_used_at_runtime() && c.contexts.iter().any(|known| known == context));
    let findings = starting_processes(input).into_iter().filter(|(context, _)| !is_declared(context)).map(|(context, mut starts)| {
        starts.sort_by_key(|fact| fact.source().split());
        let files: BTreeSet<&str> = starts.iter().map(|fact| fact.source().file()).collect();
        let names: BTreeSet<&str> = starts.iter().map(|fact| name_of_process(fact)).collect();
        let names = names.into_iter().collect::<Vec<_>>().join("、");
        let message = format!(
            "コンテキスト {context} のコードがプロセスを起動しますが（{names}）、動作で使う環境契約がありません。起動するコマンドの挙動が変わっても気づけません"
        );
        let question = "起動するコマンドの、前提にしている挙動を、spec/field.yaml の environment_contracts に書きますか";
        Finding {
            degree: files.len() as f64,
            strength: if is_visual(starts[0]) { Strength::Visual } else { Strength::Verified },
            facts: starts.iter().map(|fact| fact.id().clone()).collect(),
            ..Finding::warning("ENV-DECLARED", message, question).at([starts[0].source()])
        }
    });
    LawOutcome { findings: findings.collect(), unobserved: unread_processes(input), ..Default::default() }
}

/// プロセスの起動を表す観測事実か。Go は、os/exec への依存で表す。
fn starts_process(fact: &Fact) -> bool {
    let is_go = fact.kind() == FactKind::Relation && fact.predicate() == "imports_external" && fact.text("target") == GO_PROCESS;
    is_go || fact.predicate() == RUNS_PROCESS
}

fn is_visual(fact: &Fact) -> bool {
    fact.origin() == Origin::Visual
}

/// 起動に使う名前。目視に無ければ、出典のファイル。
fn name_of_process(fact: &Fact) -> &str {
    let target = fact.text("target");
    if target.is_empty() { fact.source().file() } else { target }
}

/// 仕様にあるコンテキストの名前。
fn known_contexts(input: &JudgeInput) -> BTreeSet<&str> {
    input.spec.context_map.iter().flat_map(|map| &map.value.contexts).map(|c| c.name.as_str()).collect()
}

/// 起動しているコードのコンテキスト。分からなければ空。目視の種類は、relation とは限らない。
fn context_of(fact: &Fact) -> &str {
    if fact.kind() == FactKind::Relation { fact.text("from_context") } else { fact.text("context") }
}

/// コンテキストごとの、プロセスを起動している所。テストのコードは、観測が読まない。
/// コード解析の根拠があれば、それだけにする。目視は、ほかに根拠が無いときだけ使う。
fn starting_processes(input: &JudgeInput) -> BTreeMap<&str, Vec<&Fact>> {
    let known = known_contexts(input);
    let mut found: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
    for fact in input.observed.facts.iter().filter(|fact| starts_process(fact)) {
        if known.contains(context_of(fact)) {
            found.entry(context_of(fact)).or_default().push(fact);
        }
    }
    for starts in found.values_mut().filter(|starts| !starts.iter().all(|fact| is_visual(fact))) {
        starts.retain(|fact| !is_visual(fact));
    }
    found
}

/// 目視で読む言語と、コンテキストの分からない目視。環境契約の欄がある案件にだけ示す。
fn unread_processes(input: &JudgeInput) -> Vec<Unobserved> {
    let Some(field) = input.spec.field.as_ref().map(|f| &f.value).filter(|f| f.environment_contracts.is_some()) else { return vec![] };
    let readers = field.code.iter().flat_map(|code| &code.readers);
    let mut langs: Vec<&str> = vec![];
    for lang in readers.filter(|r| r.by == "visual" && r.lang != NOT_PROGRAM).map(|r| r.lang.as_str()) {
        if !langs.contains(&lang) {
            langs.push(lang);
        }
    }
    let reason = "目視で読む言語なので、環境契約の書き漏れは、目視に runs_process と書かれた起動だけを検査している";
    let langs = langs.into_iter().map(|lang| Unobserved::new(format!("{lang} のコードのプロセスの起動（ENV-DECLARED）"), reason));
    // コード解析は、対応の無いファイルを自分で未観測に出す
    let known = known_contexts(input);
    let is_unplaced = |fact: &&Fact| is_visual(fact) && fact.predicate() == RUNS_PROCESS && !known.contains(context_of(fact));
    let unplaced = input.observed.facts.iter().filter(is_unplaced).map(|fact| {
        let reason = match fact.value() {
            JsonValue::Object(_) => "出典のファイルに対応するコンテキストが無いので、環境契約の書き漏れを検査していない",
            _ => "値が { \"target\": … } の形でなく、コンテキストが分からないので、環境契約の書き漏れを検査していない",
        };
        Unobserved::new(format!("{} の目視の runs_process（ENV-DECLARED）", fact.source()), reason)
    });
    langs.chain(unplaced).collect()
}
