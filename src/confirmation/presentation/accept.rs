//! `sdh accept`：人が理由を書いて、警告を受け容れる。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::sign_sheet::deadline_text;
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::judging::Judging;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::waiving::waivable;
use crate::confirmation::domain::waiver::Waiver;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::date::is_date;
use crate::foundation::infrastructure::clock::{now_rfc3339, today};
use crate::foundation::infrastructure::git;

const USAGE: &str = "使い方: sdh accept --law <法則> --at <位置> --reason <理由> [--until <見直しの期限 YYYY-MM-DD>]";

pub fn accept(args: &[String], judging: &dyn Judging, console: &mut Console) -> i32 {
    exit_code(run(args, judging, console))
}

fn run(args: &[String], judging: &dyn Judging, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("accept")
        .text("root", ".", ROOT_HELP)
        .text("law", "", "法則の ID（例：SPEC-BLUR）")
        .text("at", "", "指摘の位置（sdh check の結果の位置。例：spec/features/FEAT-0012.yaml:6）")
        .text("reason", "", "受け容れる理由（必須）")
        .text("until", "", "見直しの期限（YYYY-MM-DD。この日までは受容済み。過ぎると警告に戻る）。付けなければ期限なし");
    let Some(given) = options.parse(args, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let (law, at, reason, until) = (given.text("law"), given.text("at"), given.text("reason"), given.text("until"));
    if law.is_empty() || at.is_empty() || reason.trim().is_empty() {
        return Err(console.unusable(USAGE));
    }
    check_deadline(until, console)?;
    console.require_human()?;
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let report = judging.report(&loaded, None);
    let findings = waivable(&report, law, at, until).map_err(|refusal| console.refuse(refusal))?;
    let bundle = project.bundle_at(at).map_err(|refusal| console.refuse(refusal))?;
    for finding in &findings {
        let label = if finding.is_accepted() { format!("受容済み{}", deadline_text(finding)) } else { "警告".to_string() };
        console.say(format_args!("[{label}] {} {at} {}", finding.law, finding.message));
    }
    let term = if until.is_empty() { "見直しの期限なし".to_string() } else { format!("見直しの期限 {until}") };
    let count = findings.len();
    let question = format!("上の {count} 件を受け容れます（{term}）。工程成果物 {bundle} の確認し直しが要ります。よいですか？");
    console.ask_or_stop(question, "やめました")?;
    let (by, now) = (git::user_email(&loaded.root), now_rfc3339());
    let waiver = |message: &str| Waiver {
        law: law.into(),
        trace: at.into(),
        message: message.into(),
        reason: reason.into(),
        bundle: bundle.to_string(),
        by: by.clone(),
        at: now.clone(),
        until: until.into(),
    };
    let waivers = findings.iter().map(|finding| waiver(&finding.message)).collect();
    let path = project.save_waivers(waivers).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!("記録しました：{path}"));
    Ok(())
}

/// 期限が、今日以後の日付かを確かめる。判定（sdh check）と違い、受け容れるときは時計を読む。
fn check_deadline(until: &str, console: &mut Console) -> Outcome {
    if until.is_empty() {
        return Ok(());
    }
    if !is_date(until) {
        return Err(console.unusable(format_args!("--until は YYYY-MM-DD の日付です: {until}")));
    }
    let today = today();
    if until < today.as_str() {
        return Err(console.unusable(format_args!("見直しの期限（--until {until}）が、今日（{today}）より前です")));
    }
    Ok(())
}
