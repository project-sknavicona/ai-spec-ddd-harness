//! sdh hook：Claude Code のフックの入力を標準入力から読み、判定を標準出力に返す。

use std::io::{Read, Write};

use super::contract_text::contract_text;
use super::{EXIT_OK, EXIT_USAGE};
use crate::foundation::domain::json::{JsonValue, compact_escaped};
use crate::foundation::domain::json_read;
use crate::gate::application::gate_inputs::GateInputs;
use crate::gate::application::hook_project::HookProject;
use crate::gate::application::{stop, tool_use};
use crate::gate::domain::file_contract::FileContract;
use crate::gate::domain::hook_decision::HookDecision;
use crate::gate::domain::hook_input::{HookEvent, HookInput};
use crate::gate::domain::once_per_session::OncePerSession;
use crate::json_map;
use crate::specification::application::project_root::find_project_root;

/// 使い方の誤りのほかは、いつも 0 を返す。フックの故障で AI の作業を止めないため（INV-0701-DENY-REASON）。
pub fn hook(args: &[String], inputs: &dyn GateInputs, stdin: &mut dyn Read, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let event = if let [name] = args { HookEvent::from_argument(name) } else { None };
    let Some(event) = event else {
        let _ = writeln!(stderr, "使い方: sdh hook pre-tool-use|post-tool-use|stop（標準入力に Claude Code のフックの JSON）");
        return EXIT_USAGE;
    };
    let mut text = String::new();
    let _ = stdin.read_to_string(&mut text);
    match json_read::parse(&text) {
        Ok(json) => {
            if let Some(answer) = answer(event, &HookInput::read(&json), inputs) {
                let _ = writeln!(stdout, "{}", line(&answer));
            }
        }
        Err(e) => {
            let _ = writeln!(stderr, "フックの入力を読めません: {e}");
        }
    }
    EXIT_OK
}

/// Claude Code に返す JSON。何も返さないなら None。
fn answer(event: HookEvent, input: &HookInput, inputs: &dyn GateInputs) -> Option<JsonValue> {
    let project = HookProject::new(find_project_root(&input.cwd)?, inputs);
    let (decision, tool) = match event {
        HookEvent::PreToolUse => (tool_use::before(&project, input), input.tool_name.as_str()),
        HookEvent::PostToolUse => (tool_use::after(&project, input), input.tool_name.as_str()),
        HookEvent::Stop => (stop::stop(&project, input), ""),
    };
    match decision {
        HookDecision::Silent => None,
        HookDecision::HandOver(contract) => {
            let handed = handed_contract(&project, &input.session_id, &contract)?;
            Some(json_map! {"hookSpecificOutput" => json_map! {"hookEventName" => event.name(), "additionalContext" => handed}})
        }
        HookDecision::Refuse(reason) => {
            project.log().append_refusal(event.name(), tool, &reason);
            Some(refusal(event, &reason))
        }
    }
}

/// 拒否の JSON。実行の前は権限の判断として、実行の後と作業の終わりは差し戻しとして返す。
fn refusal(event: HookEvent, reason: &str) -> JsonValue {
    if event != HookEvent::PreToolUse {
        return json_map! {"decision" => "block", "reason" => reason};
    }
    let decision = json_map! {"hookEventName" => event.name(), "permissionDecision" => "deny", "permissionDecisionReason" => reason};
    json_map! {"hookSpecificOutput" => decision}
}

/// AI に渡す約束の文。同じセッションに同じものを渡していれば None。
fn handed_contract(project: &HookProject, session: &str, contract: &FileContract) -> Option<String> {
    let body = OncePerSession::default().excerpt(&contract_text(contract), &contract.file);
    let handed = format!("sdh contract：このファイルを書くときに守る約束です（仕様から集めたもの。判定は sdh check）。\n{body}");
    let is_first = OncePerSession::record_name(session)
        .is_none_or(|name| project.log().is_first_handover(&name, &OncePerSession::record_line(&contract.file, &handed)));
    is_first.then_some(handed)
}

/// 1 行の JSON。`<`・`>`・`&` は、そのままの文字で出す。
/// 値にもともと `\u003c` という 6 文字があると、それも置き換わり、JSON として読めなくなる（0.9.19 と同じ出力にするため。FEAT-0024-COMPAT の詳細の表）。
fn line(answer: &JsonValue) -> String {
    compact_escaped(answer).replace("\\u003c", "<").replace("\\u003e", ">").replace("\\u0026", "&")
}
