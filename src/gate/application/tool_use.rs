//! ツールの実行の前と後の判定。

use super::bash_check;
use super::hook_project::HookProject;
use crate::foundation::domain::path::{clean, is_absolute, relative_to, to_slash};
use crate::gate::domain::command_effect::{human_only_refusal, moved_folder, write_targets};
use crate::gate::domain::file_contract::FileContract;
use crate::gate::domain::hook_decision::HookDecision;
use crate::gate::domain::hook_input::HookInput;
use crate::gate::domain::shell::read_commands;
use crate::observation::application::visual;
use crate::observation::domain::source_files::VISUAL_DIR;
use crate::observation::domain::visual_entry::VisualStatus;

/// 実行の前：記録と工程の順に反する書き込みと、人だけが使うコマンドを拒否する。検査範囲のコードなら、約束を渡す。
pub fn before<'p>(project: &'p HookProject, input: &HookInput) -> HookDecision<'p> {
    match input.tool_name.as_str() {
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => before_write(project, input),
        "Bash" => {
            let refusal = bash_refusal(project, input);
            if refusal.is_none() {
                bash_check::mark_start(project);
            }
            HookDecision::refuse_if(refusal)
        }
        _ => HookDecision::Silent,
    }
}

/// 実行の後：Bash の書き込みと、AI が書いた目視を調べる。
pub fn after<'p>(project: &HookProject, input: &HookInput) -> HookDecision<'p> {
    match input.tool_name.as_str() {
        "Bash" => HookDecision::refuse_if(bash_check::refusal(project)),
        "Write" | "Edit" | "MultiEdit" => HookDecision::refuse_if(visual_refusal(project, input)),
        _ => HookDecision::Silent,
    }
}

fn before_write<'p>(project: &'p HookProject, input: &HookInput) -> HookDecision<'p> {
    let Some(path) = path_from(project, &working_folder(project, input), input.written_file()) else { return HookDecision::Silent };
    if let Some(reason) = project.write_refusal(&path) {
        return HookDecision::Refuse(reason);
    }
    let contract = project.loaded().map(|loaded| FileContract::collect(&loaded.spec, &path));
    match contract.filter(|c| c.in_scope && !c.context_name().is_empty()) {
        Some(contract) => HookDecision::HandOver(Box::new(contract)),
        None => HookDecision::Silent,
    }
}

/// コマンドを左から調べ、最初に見つけた拒否の理由を返す。
fn bash_refusal(project: &HookProject, input: &HookInput) -> Option<String> {
    let mut folder = working_folder(project, input);
    for command in read_commands(input.argument("command")) {
        if let Some(moved) = moved_folder(&command, &folder) {
            folder = moved;
            continue;
        }
        let targets = || write_targets(&command).into_iter().filter_map(|target| path_from(project, &folder, &target));
        let refusal = human_only_refusal(&command).or_else(|| targets().find_map(|path| project.write_refusal(&path)));
        if refusal.is_some() {
            return refusal;
        }
    }
    None
}

/// AI の作業フォルダー。絶対パスで渡されなければ、案件のルートにする。
fn working_folder(project: &HookProject, input: &HookInput) -> String {
    let cwd = if is_absolute(&input.cwd) { input.cwd.clone() } else { project.root.to_string_lossy().into_owned() };
    clean(&to_slash(&cwd))
}

/// フォルダー folder から見た path を、案件のルートからの相対パスにする。ルートの外なら None。
fn path_from(project: &HookProject, folder: &str, path: &str) -> Option<String> {
    if path.is_empty() || is_absolute(path) {
        return relative_to(&project.root, path);
    }
    relative_to(&project.root, &format!("{folder}/{}", to_slash(path)))
}

/// 書いた目視に誤りがあれば、行ごとの理由。古くなっただけの目視と、ほかのファイルの誤りは入れない。
fn visual_refusal(project: &HookProject, input: &HookInput) -> Option<String> {
    let path = relative_to(&project.root, input.argument("file_path"))?;
    if !path.strip_prefix(VISUAL_DIR)?.starts_with('/') {
        return None;
    }
    let entries = visual::entries(&project.root);
    let invalid = entries.iter().filter(|e| e.file() == path && e.status() == VisualStatus::Invalid);
    let reasons: Vec<String> = invalid.map(|e| format!("{} 行目：{}", e.line(), e.reason())).collect();
    (!reasons.is_empty()).then(|| format!("{path} の目視に誤りがあります。直してください：{}", reasons.join("／")))
}
