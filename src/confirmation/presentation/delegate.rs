//! `sdh delegate`：人が、この作業の審査・承認を AI の合議に任せるか、任せるのをやめる。

use super::console::{Console, Outcome, Stopped, exit_code, take_yes};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::refusal::Refusal;
use crate::confirmation::domain::delegation::Delegation;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::infrastructure::clock::now_rfc3339;

const CHANGE_HELP: &str = "変更要求の作業として任せる（そのストーリーの変更要求を確認するまで）。付けなければ、実装と検証を確認するまで";
const USAGE: &str = "使い方: sdh delegate --story <STORY-…> [--change] [-y]　／　sdh delegate --revoke [-y]";

pub fn delegate(args: &[String], console: &mut Console) -> i32 {
    exit_code(run(args, console))
}

fn run(args: &[String], console: &mut Console) -> Outcome {
    let (yes, rest) = take_yes(args);
    let options = CommandOptions::new("delegate")
        .text("root", ".", ROOT_HELP)
        .text("story", "", "任せる作業のもとになったストーリーの ID（STORY-…）")
        .switch("change", CHANGE_HELP)
        .switch("revoke", "任せるのをやめる（この後の審査・承認は、人が都度行う）");
    let Some(given) = options.parse(&rest, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    console.require_human()?;
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let mut records = project.records.delegations().map_err(|reason| console.unusable(reason))?;
    let who = console.who(given.text("root"), "任せた人")?;
    if given.is_on("revoke") {
        confirm_revoking(&project, yes, console)?;
        records.revoke_latest(&now_rfc3339());
    } else {
        let (story, is_change) = (given.text("story"), given.is_on("change"));
        confirm_entrusting(&project, story, is_change, yes, console)?;
        records.add(Delegation::new(story, is_change, &who, &now_rfc3339()));
    }
    let path = project.records.save_delegations(&records).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!("記録しました：{path}（この記録をコミットしてください）"));
    Ok(())
}

/// 任せるのをやめてよいかを確かめる。
fn confirm_revoking(project: &ConfirmedProject, yes: bool, console: &mut Console) -> Outcome {
    let Some(active) = project.active_delegation() else {
        return Err(console.refuse(Refusal::not_allowed("今、AI に任せている作業はありません")));
    };
    console.say(format_args!("ストーリー {} の作業を AI に任せるのをやめます。この後の審査・承認は、人が都度行います", active.story));
    if yes { Ok(()) } else { console.ask_or_stop("やめますか？", "やめませんでした") }
}

/// ストーリー id の作業を任せてよいかを確かめる。
fn confirm_entrusting(project: &ConfirmedProject, id: &str, is_change: bool, yes: bool, console: &mut Console) -> Outcome {
    if id.is_empty() {
        return Err(console.unusable(USAGE));
    }
    let Some(story) = project.loaded.spec.stories.iter().map(|s| &s.value).find(|s| s.id == id) else {
        return Err(console.unusable(format_args!("ストーリー {id} はありません（spec/stories/）")));
    };
    if let Some(active) = project.active_delegation() {
        let text = format!("ストーリー {} の作業を、もう AI に任せています。先に終わらせるか、sdh delegate --revoke でやめてください", active.story);
        return Err(console.refuse(Refusal::not_allowed(text)));
    }
    let until = if is_change { format!("ストーリー {id} の変更要求（change:<ID>）") } else { "実装と検証（verify）".to_string() };
    console.say(format_args!("ストーリー {id}：{}として、{}。なぜなら、{}", story.who, story.want, story.so_that));
    console.say(format_args!(
        "この作業の審査・承認を、AI の合議（賛成派 2・中立 1・反対派 2 の 5 体の多数決）に任せます。任せるのは {until} を確認するまでの 1 回だけです。次の作業では、もう一度決めます"
    ));
    if yes { Ok(()) } else { console.ask_or_stop("任せますか？", "任せませんでした（審査・承認は、人が都度行います）") }
}
