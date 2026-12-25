//! `sdh undo`：人が、自分のいちばん新しい審査・承認を取り消す。

use std::path::Path;

use super::console::{Console, Outcome, Stopped, exit_code, take_yes};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::refusal::Refusal;
use crate::confirmation::application::signing::day_of;
use crate::confirmation::application::undoing::{apply_undo, owner_of, plan_undo};
use crate::confirmation::domain::same_person::SamePerson;
use crate::confirmation::domain::undo::UndoFile;
use crate::foundation::domain::args::CommandOptions;

const YES_HELP: &str = "取り消しの確認（[y/N]）を y と答えたものとして進める";

pub fn undo(args: &[String], console: &mut Console) -> i32 {
    exit_code(run(args, console))
}

fn run(args: &[String], console: &mut Console) -> Outcome {
    let (yes, rest) = take_yes(args);
    let options = CommandOptions::new("undo").text("root", ".", ROOT_HELP).switch("y", YES_HELP).switch("yes", YES_HELP);
    let Some(given) = options.parse(&rest, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let yes = yes || given.is_on("y") || given.is_on("yes");
    if !given.positional().is_empty() {
        return Err(console.unusable("使い方: sdh undo [-y]（いちばん新しい審査・承認を取り消す）"));
    }
    console.require_human()?;
    let root = Path::new(given.text("root"));
    let Some(plan) = plan_undo(root).map_err(|reason| console.unusable(reason))? else {
        return Err(console.refuse(Refusal::not_allowed("取り消す審査・承認の記録がありません")));
    };
    let who = console.who(given.text("root"), "取り消す人")?;
    let confirmed = format!("いちばん新しい確認（{}・{}）", plan.at, plan.by);
    if !SamePerson::is(&owner_of(root, &plan), &who) {
        let text = format!("{confirmed}は、あなた（{who}）の記録ではないので取り消せません。取り消せるのは、記録した本人だけです");
        return Err(console.refuse(Refusal::not_allowed(text)));
    }
    console.say(format_args!("{confirmed}を取り消します"));
    plan.files.iter().for_each(|file| console.say(file_text(file)));
    for (path, count) in &plan.resolutions {
        console.say(format_args!("  - {path}：この確認で残した「そのまま認めた」{count} 件を削除する（次の確認で、また理由を聞く）"));
    }
    if yes {
        console.say("\n取り消します（-y）");
    } else {
        console.ask_or_stop("\n取り消しますか？", "やめました")?;
    }
    let done = apply_undo(root, &plan).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!(
        "取り消しました：{}（この変更をコミットしてください。続けて sdh undo を打てば、その前の確認も取り消せます）",
        done.join("・")
    ));
    Ok(())
}

/// 記録 1 つを、どう戻すか。
fn file_text(file: &UndoFile) -> String {
    let UndoFile { path, current, previous } = file;
    let via = if current.via.is_empty() { String::new() } else { format!("（{} の確認にまとめたもの）", current.via) };
    let what = format!("{path}：{} の{}{via}", current.bundle, current.signoff_kind().text());
    match previous {
        Some(previous) => {
            let record = &previous.record;
            format!("  - {what}を取り消し、前の記録（{}・{}）に復元する", day_of(&record.at), record.by)
        }
        None => format!("  - {what}を取り消す（前の記録が無いので、記録を削除する）"),
    }
}
