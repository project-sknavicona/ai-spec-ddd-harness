//! `sdh complete`：AI に任せた作業の出来上がりを、任せた人が確かめて承諾する。

use super::console::{Console, Outcome, Stopped, exit_code, take_yes};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::completing::Completion;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::refusal::Refusal;
use crate::confirmation::domain::delegation::{DelegationRecords, Work};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::infrastructure::clock::now_rfc3339;
use crate::foundation::infrastructure::git;

const USAGE: &str = "使い方: sdh complete [-y]（AI に任せた作業を承諾する。ほかの引数は無い）";
const DECLINED: &str = "承諾しませんでした。足りない点を AI に伝えれば、同じ委任のまま直せます（期限が過ぎていれば、sdh delegate でもう一度任せます）";

pub fn complete(args: &[String], console: &mut Console) -> i32 {
    exit_code(run(args, console))
}

fn run(args: &[String], console: &mut Console) -> Outcome {
    let (yes, rest) = take_yes(args);
    let options = CommandOptions::new("complete").text("root", ".", ROOT_HELP);
    let given = options.parse(&rest, console.stderr).ok_or(Stopped(EXIT_USAGE))?;
    if !given.positional().is_empty() {
        return Err(console.unusable(USAGE));
    }
    console.require_human()?;
    let loaded = console.load(given.text("root"))?;
    if git::is_merging(&loaded.root) {
        let text = "git のマージの途中です。先にマージをコミットしてください（途中で書いた承諾は、sdh merge-records で置き換わって消えます）";
        return Err(console.refuse(Refusal::not_allowed(text)));
    }
    let project = ConfirmedProject::new(&loaded);
    let mut records = project.delegations().map_err(|reason| console.unusable(reason))?;
    let who = console.who(given.text("root"), "承諾する人")?;
    let works = records.works_for(&who);
    let Some((work, waiting)) = works.own.split_first() else {
        let others: Vec<String> = works.others.iter().map(others_text).collect();
        return Err(console.refuse(Refusal::not_allowed("承諾する作業はありません（検証か変更要求を確認した後の、あなたが任せた作業だけを承諾できます）").with_items(&others)));
    };
    let hint = waiting_text(&project, &records, &who, work, waiting);
    let completion = project.completion_of(work).map_err(|problem| {
        let stopped = console.refuse(problem.refusal().clone());
        console.say(format_args!("次にすること：{}", problem.next_step()));
        console.write(&hint);
        stopped
    })?;
    console.write(sheet_text(work, &completion));
    let report = project.risk_report(Some(&work.oldest().at));
    let lines = [report.remaining_lines(false), report.accepted_lines()].concat();
    lines.iter().for_each(|line| console.say(line));
    if !yes && let Err(stopped) = console.ask_or_stop("承諾しますか？", DECLINED) {
        console.write(&hint);
        return Err(stopped);
    }
    records.complete(work.newest(), &now_rfc3339(), &completion.completed);
    let path = project.records.save_delegations(&records).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!("承諾しました：{path}（この記録をコミットしてください）"));
    Ok(())
}

/// ほかの人の承諾を待っている作業。
fn others_text(work: &Work) -> String {
    format!("ストーリー {} の作業は、任せた人（{}）の承諾を待っています", work.story(), work.newest().by)
}

/// 承諾する作業と、確認の一覧。
fn sheet_text(work: &Work, completion: &Completion) -> String {
    let newest = work.newest();
    let kind = if newest.is_change() { "変更要求" } else { "実装と検証" };
    let mut text = format!("ストーリー {} の作業（{kind}まで）を承諾します\n  任せた日時：{}\n  承諾する確認：\n", work.story(), newest.at);
    for confirmed in &completion.completed {
        text.push_str(&format!("    - {}（{}）\n", confirmed.bundle, confirmed.at));
    }
    if completion.is_code_unchecked {
        text.push_str("  AI レビューの記録が無いので、確認の後にコードが変わったかは調べていません\n");
    }
    text + "承諾は取り消せません。出来上がりを使って確かめてから答えてください\n"
}

/// 承諾しなかったときに添える、ほかの承諾待ちの作業。無ければ空。
fn waiting_text(project: &ConfirmedProject, records: &DelegationRecords, who: &str, work: &Work, waiting: &[Work]) -> String {
    if waiting.is_empty() {
        return String::new();
    }
    let stories: Vec<&str> = waiting.iter().map(Work::story).collect();
    let is_revocable = records.to_revoke(who, &project.state_in(records)).is_some_and(|target| target.is_same_work(work.newest()));
    let revoke = if is_revocable { "。今の作業を sdh delegate --revoke でやめても、次に進めます" } else { "" };
    format!(
        "ほかに、ストーリー {} の作業も承諾を待っています。今の作業（ストーリー {}）を承諾すれば、次に承諾できます{revoke}\n",
        stories.join("・"),
        work.story()
    )
}
