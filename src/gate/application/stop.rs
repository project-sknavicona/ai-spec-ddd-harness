//! 作業の終わりの判定（INV-0704-STOP-ONCE）。

use super::hook_project::HookProject;
use crate::gate::domain::hook_decision::{HookDecision, joined};
use crate::gate::domain::hook_input::HookInput;
use crate::verdict::domain::finding::Severity;

/// 最後のコミットに無かったエラーが残っていれば、差し戻す。差し戻した後の 2 回目は、AI が作業を終えられるよう何も返さない。
pub fn stop<'p>(project: &HookProject, input: &HookInput) -> HookDecision<'p> {
    if input.stop_hook_active {
        return HookDecision::Silent;
    }
    let Some(findings) = project.inputs.new_findings(&project.root) else { return HookDecision::Silent };
    let errors = findings.iter().filter(|f| f.severity == Severity::Error);
    let errors: Vec<String> = errors.map(|f| format!("{} {} {}", f.law, f.trace.first().map_or("", String::as_str), f.message)).collect();
    let reason = (!errors.is_empty()).then(|| format!("この作業で新たに生じたエラーが残っています（sdh check --new-only）：{}", joined(errors)));
    HookDecision::refuse_if(reason)
}
