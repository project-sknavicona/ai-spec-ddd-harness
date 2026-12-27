//! 環境契約の法則：ENV-ASSUMPTION・ENV-DECLARED。状態の決め方は [`environment_state`](crate::verdict::domain::environment_state) にある。

use std::collections::{BTreeMap, BTreeSet};

use crate::attestation::domain::environment_record::path_of;
use crate::observation::domain::fact::{Fact, FactKind};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::environment::{BY_MANUAL, BY_TEST, EnvironmentContract, one_line};
use crate::specification::domain::vocabulary::READ_BY_ANALYSIS;
use crate::verdict::domain::environment_state::{AssumptionState, EnvironmentState, environment_states};
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// プロセスを起動する Go のパッケージ。
const GO_PROCESS: &str = "os/exec";
/// プロセスの起動を調べる対象にしない言語：調べている Go と、プログラムではない Cedar のスキーマ。
const NOT_UNOBSERVED: [&str; 2] = ["go", "cedar"];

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
    let findings = starting_processes(&input.observed.facts).into_iter().filter(|(context, _)| !is_declared(context)).map(|(context, mut imports)| {
        imports.sort_by_key(|fact| fact.source().split());
        let files: BTreeSet<&str> = imports.iter().map(|fact| fact.source().file()).collect();
        let message = format!(
            "コンテキスト {context} の Go のコードが os/exec でプロセスを起動しますが、動作で使う環境契約がありません。起動するコマンドの挙動が変わっても気づけません"
        );
        let question = "起動するコマンドの、前提にしている挙動を、spec/field.yaml の environment_contracts に書きますか";
        Finding {
            degree: files.len() as f64,
            facts: imports.iter().map(|fact| fact.id().clone()).collect(),
            ..Finding::warning("ENV-DECLARED", message, question).at([imports[0].source()])
        }
    });
    LawOutcome { findings: findings.collect(), unobserved: other_languages(input), ..Default::default() }
}

/// コンテキストごとの、os/exec を import している所。テストのファイルの import は、観測が読まない。
fn starting_processes(facts: &[Fact]) -> BTreeMap<&str, Vec<&Fact>> {
    let mut found: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
    let imports = facts.iter().filter(|f| f.kind() == FactKind::Relation && f.predicate() == "imports_external" && f.text("target") == GO_PROCESS);
    for import in imports.filter(|f| !f.text("from_context").is_empty()) {
        found.entry(import.text("from_context")).or_default().push(import);
    }
    found
}

/// Go のほかの言語は、外部への依存を観測していない。環境契約の欄がある案件にだけ示す。
fn other_languages(input: &JudgeInput) -> Vec<Unobserved> {
    let Some(field) = input.spec.field.as_ref().map(|f| &f.value).filter(|f| f.environment_contracts.is_some()) else { return vec![] };
    let analyzed = field.code.iter().flat_map(|code| &code.readers).filter(|r| r.by == READ_BY_ANALYSIS);
    let mut langs: Vec<&str> = vec![];
    for lang in analyzed.map(|r| r.lang.as_str()).filter(|lang| !NOT_UNOBSERVED.contains(lang)) {
        if !langs.contains(&lang) {
            langs.push(lang);
        }
    }
    let reason = "外部への依存を観測していないので、環境契約の書き漏れを検査していない（検査するのは Go だけ）";
    langs.into_iter().map(|lang| Unobserved::new(format!("{lang} のコードのプロセスの起動（ENV-DECLARED）"), reason)).collect()
}
