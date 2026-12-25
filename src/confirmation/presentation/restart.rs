//! `sdh restart`：人が、工程を最初から見直すと決める。審査・承認の記録は消さず、回数だけを 0 に戻す。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::domain::restart::{Restart, restart_stage, stage_names};
use crate::confirmation::domain::round::COUNTED_STAGES;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::infrastructure::clock::now_rfc3339;
use crate::specification::domain::bundle::Stage;

const NO_ORIGIN: &str =
    "すべての工程が確認済みなので、直しの起点がありません。見直し始める工程を指定してください（sdh restart <工程> --reason <理由>）";

pub fn restart(args: &[String], console: &mut Console) -> i32 {
    exit_code(run(args, console))
}

fn run(args: &[String], console: &mut Console) -> Outcome {
    let options = CommandOptions::new("restart").text("root", ".", ROOT_HELP).text("reason", "", "見直す理由（必須）");
    let Some(given) = options.parse(args, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let reason = given.text("reason");
    if given.positional().len() > 1 || reason.trim().is_empty() {
        return Err(console.unusable(format_args!("使い方: sdh restart [<工程>（{}）] --reason <理由>", stage_names())));
    }
    console.require_human()?;
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let origin = project.origin();
    let from = match given.positional().first() {
        Some(name) => restart_stage(name).map_err(|problem| console.unusable(problem))?,
        None => origin.ok_or_else(|| console.unusable(NO_ORIGIN))?,
    };
    let who = console.who(given.text("root"), "見直す人")?;
    let mut records = project.records.restarts().map_err(|reason| console.unusable(reason))?;
    let from_name = from.name();
    console.say(format_args!("工程を {from_name} から一から見直します（直しの起点：{}）", origin.map_or("なし", Stage::name)));
    for stage in COUNTED_STAGES.into_iter().filter(|stage| *stage >= from) {
        console.say(format_args!("  {}：これまで {} 回 → 0 回にする", stage.name(), project.rounds_used(stage)));
    }
    console.say(format_args!("審査・承認の記録は削除しません。{from_name} から順に、工程ごとに確認し直します"));
    console.ask_or_stop("見直しますか？", "やめました")?;
    records.add(Restart { from: from_name.into(), reason: reason.into(), by: who, at: now_rfc3339() });
    let path = project.records.save_restarts(&records).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!("記録しました：{path}（この記録をコミットしてください）"));
    Ok(())
}
