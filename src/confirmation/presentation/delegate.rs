//! `sdh delegate`：人が、この作業の審査・承認を AI の合議に任せるか、任せるのをやめる。

use super::console::{Console, Outcome, Stopped, exit_code, take_yes};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::refusal::Refusal;
use crate::confirmation::domain::delegation::{DEADLINE_DAYS, Delegation, DelegationRecords, DelegationState};
use crate::confirmation::domain::same_person::SamePerson;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::infrastructure::clock::now_rfc3339;
use crate::specification::domain::story::Story;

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
    let mut records = project.delegations().map_err(|reason| console.unusable(reason))?;
    let who = console.who(given.text("root"), "任せた人")?;
    if given.is_on("revoke") {
        let target = confirm_revoking(&project, &records, &who, yes, console)?;
        records.revoke(&target, &now_rfc3339());
    } else {
        let is_change = given.is_on("change");
        let story = story_to_entrust(&project, given.text("story"), console)?;
        let new = Delegation::new(&story.id, is_change, &who, &now_rfc3339()).until_completed();
        let left = confirm_entrusting(&project, &records, story, &new, yes, console)?;
        if let Some(left) = left {
            records.revoke(&left, &new.at);
        }
        records.add(new);
    }
    let path = project.records.save_delegations(&records).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!("記録しました：{path}（この記録をコミットしてください）"));
    Ok(())
}

/// 任せるのをやめてよいかを確かめ、やめる作業のいちばん新しい委任を返す。
fn confirm_revoking(project: &ConfirmedProject, records: &DelegationRecords, who: &str, yes: bool, console: &mut Console) -> Result<Delegation, Stopped> {
    let Some(target) = records.to_revoke(who, &project.state_in(records)) else {
        return Err(console.refuse(Refusal::not_allowed("今、AI に任せている作業はありません")));
    };
    console.say(format_args!("ストーリー {} の作業を AI に任せるのをやめます。この後の審査・承認は、人が都度行います", target.story));
    if !yes {
        console.ask_or_stop("やめますか？", "やめませんでした")?;
    }
    Ok(target)
}

/// 任せる作業のもとになったストーリー。番号が一致するものが 2 つ以上あれば、どれかを選ばずに拒否する。
fn story_to_entrust<'a>(project: &ConfirmedProject<'a>, id: &str, console: &mut Console) -> Result<&'a Story, Stopped> {
    if id.is_empty() {
        return Err(console.unusable(USAGE));
    }
    match project.loaded.spec.stories_of(id).as_slice() {
        [] => Err(console.unusable(format_args!("ストーリー {id} はありません（spec/stories/）"))),
        [story, others @ ..] if others.is_empty() || story.id == id => Ok(story),
        several => {
            let ids: Vec<&str> = several.iter().map(|story| story.id.as_str()).collect();
            let ids = ids.join("・");
            Err(console.unusable(format_args!("番号 {id} のストーリーが 2 つ以上あります（{ids}）。キーワードまで付けて指定してください")))
        }
    }
}

/// ストーリー story の作業を任せてよいかを確かめる。承諾しないまま終える作業があれば、そのいちばん新しい委任を返す。
fn confirm_entrusting(
    project: &ConfirmedProject,
    records: &DelegationRecords,
    story: &Story,
    new: &Delegation,
    yes: bool,
    console: &mut Console,
) -> Result<Option<Delegation>, Stopped> {
    let id = &story.id;
    let state = project.state_in(records);
    if let (DelegationState::Active, Some(active)) = (&state, records.latest()) {
        let text = format!("ストーリー {} の作業を、もう AI に任せています。先に終わらせるか、sdh delegate --revoke でやめてください", active.story);
        return Err(console.refuse(Refusal::not_allowed(text)));
    }
    let until = if new.is_change() { format!("ストーリー {id} の変更要求（change:<ID>）") } else { "実装と検証（verify）".to_string() };
    console.say(format_args!("ストーリー {id}：{}として、{}。なぜなら、{}", story.who, story.want, story.so_that));
    console.say(format_args!(
        "この作業の審査・承認を、AI の合議（賛成派 2・中立 1・反対派 2 の 5 体の多数決）に任せます。任せるのは、この 1 回の作業だけです。次の作業では、もう一度決めます"
    ));
    console.say(format_args!(
        "{until} を確認した後も、あなたが出来上がりを確かめて sdh complete で承諾するまで、同じ委任のまま直しを頼めます。AI の合議に使える期限は、{until} を最初に確認してから {DEADLINE_DAYS} 日です"
    ));
    let left = show_awaiting(records, &state, new, console);
    if !yes {
        console.ask_or_stop("任せますか？", "任せませんでした（審査・承認は、人が都度行います）")?;
    }
    Ok(left)
}

/// 承諾を待っている作業が、新しい委任でどうなるかを示す。承諾しないまま終える作業があれば、そのいちばん新しい委任を返す。
fn show_awaiting(records: &DelegationRecords, state: &DelegationState, new: &Delegation, console: &mut Console) -> Option<Delegation> {
    let is_awaiting = matches!(state, DelegationState::Awaiting(_) | DelegationState::Expired(_));
    if let Some(latest) = records.latest().filter(|latest| is_awaiting && !SamePerson::is(&latest.by, &new.by)) {
        console.say(format_args!("{} が任せたストーリー {} の作業は、承諾待ちのまま変わりません", latest.by, latest.story));
    }
    let own = records.completion_pending_works().into_iter().find(|work| work.is_by(&new.by))?;
    if own.newest().is_same_work(new) {
        console.say(format_args!("承諾していない、ストーリー {} の作業の続きとして任せます", own.story()));
        return None;
    }
    console.say(format_args!(
        "注意：ストーリー {} の作業は、まだ承諾していません。任せると、承諾しないまま終えます。終えたくなければ、任せずに、先に sdh complete で承諾してください",
        own.story()
    ));
    Some(own.newest().clone())
}
