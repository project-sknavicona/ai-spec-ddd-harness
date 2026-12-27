//! sdh env list：環境契約と環境の組ごとの状態を、一覧にする。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::one_collector::OneCollector;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::json::{self, JsonValue};
use crate::specification::domain::environment::{method_label, one_line};
use crate::verdict::domain::environment_state::EnvironmentState;

pub const USAGE: &str = "使い方: sdh env list [--today <日付>] [--format text|json]";

pub fn list(args: &[String], collector: &OneCollector, console: &mut Console) -> i32 {
    exit_code(run(args, collector, console))
}

fn run(args: &[String], collector: &OneCollector, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("env list").text("root", ".", ROOT_HELP).text("format", "text", "出力の形（text / json）");
    let options = options.text("today", "", "今日の日付（YYYY-MM-DD）。確認した結果が古いかを、この日付と比較する。渡さなければ確認しない");
    let given = options.parse(args, console.stderr).ok_or(Stopped(EXIT_USAGE))?;
    if !given.positional().is_empty() {
        return Err(console.unusable(USAGE));
    }
    let today = console.today(given.text("today"))?;
    let format = given.text("format");
    if !matches!(format, "text" | "json") {
        return Err(console.unusable(format_args!("--format は text・json のどちらかです: {format}")));
    }
    let loaded = console.load(given.text("root"))?;
    let states = collector.environment_states(&loaded, today);
    console.write(if format == "json" { to_json(&states) } else { to_text(&states) });
    Ok(())
}

fn to_json(states: &[EnvironmentState]) -> String {
    let item = |s: &EnvironmentState| {
        JsonValue::object([
            ("id", JsonValue::str(&s.contract.id)),
            ("statement", JsonValue::str(&s.contract.statement)),
            ("environment", JsonValue::str(&s.environment)),
            ("used_in", JsonValue::strs(&s.contract.used_in)),
            ("contexts", JsonValue::strs(&s.contract.contexts)),
            ("breaks", JsonValue::str(&s.contract.breaks)),
            ("method", JsonValue::str(s.contract.method())),
            ("state", JsonValue::str(s.state.name())),
            ("reason", JsonValue::str(&s.reason)),
            ("failed", JsonValue::strs(&s.failed)),
            ("checked_at", JsonValue::str(&s.checked_at)),
            ("version", JsonValue::str(&s.version)),
            ("expected_version", JsonValue::str(&s.contract.version)),
            ("max_age_days", JsonValue::Int(s.max_age_days)),
            ("age_unchecked", JsonValue::Bool(s.age_unchecked)),
        ])
    };
    json::pretty(&JsonValue::object([("environment_states", JsonValue::Array(states.iter().map(item).collect()))]))
}

fn to_text(states: &[EnvironmentState]) -> String {
    if states.is_empty() {
        return "環境契約はありません（field.yaml の environment_contracts に書いていない）\n".into();
    }
    let mut lines = vec![];
    for s in states {
        let age = if s.age_unchecked { "（古さは確認していない）" } else { "" };
        lines.push(format!("{}（環境 {}）：{}{age}", s.contract.id, s.environment, s.state.label()));
        lines.push(format!("  前提：{}", one_line(&s.contract.statement)));
        lines.push(format!("  使う場面：{}", s.contract.scenes()));
        lines.push(format!("  崩れたときに起きること：{}", one_line(&s.contract.breaks)));
        lines.push(format!("  検証の手段：{}", method_label(s.contract.method())));
        lines.push(format!("  確認した時刻：{}", if s.checked_at.is_empty() { "（確認した結果が無い）" } else { &s.checked_at }));
        let optional = [("バージョン", s.version.clone()), ("失敗したテスト", s.failed.join("、")), ("理由", one_line(&s.reason))];
        lines.extend(optional.into_iter().filter(|(_, value)| !value.is_empty()).map(|(title, value)| format!("  {title}：{value}")));
    }
    lines.join("\n") + "\n"
}
