//! `sdh merge-records`：git のマージの途中で、確認の記録を決まった内容に合わせる。

use std::path::Path;

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_FAIL, EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::merging::{LatestDelegation, apply_merge, latest_delegation, merge_outcome};
use crate::confirmation::domain::delegation::DelegationState;
use crate::foundation::domain::args::CommandOptions;

const NOT_MERGING: &str = "相手のコミットが 1 つの git のマージの途中ではありません。git merge --no-commit --no-ff <相手のブランチ> で始めてから実行してください";

pub fn merge_records(args: &[String], console: &mut Console) -> i32 {
    exit_code(run(args, console))
}

fn run(args: &[String], console: &mut Console) -> Outcome {
    let options = CommandOptions::new("merge-records").text("root", ".", ROOT_HELP);
    let given = options.parse(args, console.stderr).ok_or(Stopped(EXIT_USAGE))?;
    if !given.positional().is_empty() {
        return Err(console.unusable("使い方: sdh merge-records（git のマージの途中で、確認の記録を合わせる）"));
    }
    let root = Path::new(given.text("root"));
    let outcome = merge_outcome(root).ok_or_else(|| console.unusable(NOT_MERGING))?.map_err(|reason| console.unusable(reason))?;
    let report = apply_merge(root, outcome).map_err(|reason| console.unusable(reason))?;
    for (path, merged) in &report.rewritten {
        let deleted = if merged.blob.is_none() { "（削除）" } else { "" };
        console.say(format_args!("{path}：{}{deleted}", merged.source.text()));
    }
    if report.rewritten.is_empty() {
        console.say("書き換えた記録はありません");
    }
    let latest = latest_delegation(root);
    console.say(latest_text(&latest));
    if report.unreadable.is_empty() {
        console.say("次にすること：");
        console.say("  - 変わった記録を git add し、ほかの衝突も直して、マージをコミットする");
        console.say("  - コミットを終えたら、確認し直す工程を sdh status で確かめる");
        let revoke = if latest.state == Some(DelegationState::Active) { "。別の作業に任されたままなら、先に sdh delegate --revoke が要る" } else { "" };
        console.say(format_args!("  - 委任が使えないか、自分の作業のものでなければ、人に sdh delegate --story <ストーリー> を頼む{revoke}"));
        return Ok(());
    }
    for unreadable in &report.unreadable {
        let _ = writeln!(console.stderr, "{}", unreadable.text());
    }
    let _ = writeln!(
        console.stderr,
        "上の記録は、内容を決められないので書き換えていません。人に端末で直してもらってください。直した後は、sdh merge-records をやり直さずに、git add してコミットしてください"
    );
    Err(Stopped(EXIT_FAIL))
}

fn latest_text(latest: &LatestDelegation) -> String {
    let state = match &latest.state {
        Some(DelegationState::None) => return "いちばん新しい委任：委任が無い".into(),
        Some(DelegationState::Active) => "任されている".to_string(),
        Some(DelegationState::Awaiting(deadline)) => format!("承諾待ち（AI の合議に使えるのは {deadline} まで）"),
        Some(DelegationState::Expired(deadline)) => format!("期限が過ぎた（{deadline}）。承諾はできる"),
        Some(DelegationState::Accepted(at)) => format!("承諾した（{at}）"),
        Some(DelegationState::Used(at)) => format!("使い終わった（{at}）"),
        Some(DelegationState::Revoked) => "やめた".into(),
        None => "使えるかは分からない（記録を読めない）".into(),
    };
    match &latest.delegation {
        Some(delegation) => format!("いちばん新しい委任：{}（{}）：{state}", delegation.story, delegation.at),
        None => format!("いちばん新しい委任：{state}"),
    }
}
