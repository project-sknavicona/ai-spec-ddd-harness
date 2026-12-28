//! 環境契約：前提にしている環境の挙動と、環境ごとの状態。

use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::specification::domain::environment::{EnvironmentContract, Verify, method_label};
use crate::verdict::domain::decision_point::wording::context_label;
use crate::verdict::domain::environment_state::EnvironmentState;

const LEAD: &str = "環境契約とは、このシステムが前提にしている、環境（OS・コマンド・通信など）の挙動です。前提が崩れると、コードを変えていなくても動かなくなります。確認した結果は環境ごとに残り、崩れていれば sdh check が失敗します。";

pub fn section(page: &mut PageWriter, given: &Materials) {
    let written = given.spec.field.as_ref().and_then(|d| d.value.environment_contracts.as_ref());
    let count = written.map_or(0, Vec::len);
    page.h2("field-environment", &format!("環境契約{}", if count > 0 { format!("（{count} 件）") } else { String::new() }));
    page.push(&format!("<p class=\"lead2\">{LEAD}</p>"));
    let Some(contracts) = written else { return page.push("<p class=\"whymiss\">書かれていません。</p>") };
    if contracts.is_empty() {
        page.push("<p>前提にしている環境の挙動はありません（仕様に明記）。</p>");
    }
    for contract in contracts {
        card(page, given, contract);
    }
}

fn card(page: &mut PageWriter, given: &Materials, contract: &EnvironmentContract) {
    let id = format!("environment-{}", contract.id);
    page.h3(&id, &contract.id);
    let contexts: Vec<String> = contract.contexts.iter().map(|context| context_label(&given.spec, context)).collect();
    let rows = [
        ("前提", page.values.text(&contract.statement)),
        ("使う場面", esc(&contract.scenes())),
        ("使うコンテキスト", if contexts.is_empty() { "―".into() } else { esc(&contexts.join("、")) }),
        ("検証の手段", method(contract)),
        ("崩れたときに起きること", page.values.text(&contract.breaks)),
    ];
    let rows: String = rows.iter().map(|(title, value)| format!("<tr><th>{title}</th><td>{value}</td></tr>")).collect();
    page.push(&format!("<table class=\"kv\">{rows}</table>"));
    page.table_head(&["環境", "状態", "確認した時刻", "理由"]);
    for state in given.environments.iter().filter(|s| s.contract.id == contract.id) {
        let checked = if state.checked_at.is_empty() { "―".into() } else { esc(&state.checked_at) };
        let cells = [esc(&state.environment), label(state), checked, reason(state)];
        page.tr(&format!("{id}-{}", state.environment), &format!("{} {}", contract.id, state.environment), &cells);
    }
    page.table_end();
}

/// 検証の手段と、書いてある手順・通知の方法・理由・バージョン。
fn method(contract: &EnvironmentContract) -> String {
    let label = esc(method_label(contract.method()));
    let none = Verify::default();
    let Verify { procedure, notice, reason, .. } = contract.verify.as_ref().unwrap_or(&none);
    let details = [("手順", procedure), ("通知の方法", notice), ("理由", reason), ("前提のバージョン", &contract.version)];
    let details = details.iter().filter(|(_, value)| !value.is_empty()).map(|(title, value)| format!("<div class=\"dim\">{title}：{}</div>", esc(value)));
    label + &details.collect::<String>()
}

fn label(state: &EnvironmentState) -> String {
    let age = if state.age_unchecked { "<div class=\"dim\">古さは確認していない</div>" } else { "" };
    format!("<b>{}</b>{age}", state.state.label())
}

fn reason(state: &EnvironmentState) -> String {
    let failed = if state.failed.is_empty() { String::new() } else { format!("失敗したテスト：{}", state.failed.join("、")) };
    let shown: Vec<&str> = [failed.as_str(), state.reason.as_str()].into_iter().filter(|text| !text.is_empty()).collect();
    if shown.is_empty() { "―".into() } else { esc(&shown.join("。")) }
}
