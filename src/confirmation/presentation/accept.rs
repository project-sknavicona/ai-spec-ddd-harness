//! `sdh accept`：人が理由を書いて、警告か、AI が許容しなかったリスクを容認する。

use super::console::{Console, Outcome, Stopped, exit_code, take_yes};
use super::sign_sheet::deadline_text;
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::judging::Judging;
use crate::confirmation::application::refusal::Refusal;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::risks::risk_line;
use crate::confirmation::application::waiving::waivable;
use crate::confirmation::domain::level::{LEVEL_NAMES, FindingLevel};
use crate::confirmation::domain::risk::{AcceptedRisk, RiskRecords};
use crate::confirmation::domain::waiver::Waiver;
use crate::foundation::domain::args::{CommandOptions, ParsedArgs};
use crate::foundation::domain::date::is_date;
use crate::foundation::infrastructure::clock::{now_rfc3339, today};
use crate::foundation::infrastructure::git;

const USAGE: &str = "使い方: sdh accept --law <法則> --at <位置> --reason <理由> [--until <見直しの期限 YYYY-MM-DD>]
　　　　　sdh accept --risk <内容> --at <位置> --level <レベル> --reason <理由> [--until <期限 YYYY-MM-DD>] [-y]
　　　　　sdh accept --list
　　　　　sdh accept --remove --risk <内容> --at <位置> [-y]";

pub fn accept(args: &[String], judging: &dyn Judging, console: &mut Console) -> i32 {
    exit_code(run(args, judging, console))
}

fn run(args: &[String], judging: &dyn Judging, console: &mut Console) -> Outcome {
    let (yes, rest) = take_yes(args);
    let options = CommandOptions::new("accept")
        .text("root", ".", ROOT_HELP)
        .text("law", "", "法則の ID（例：SPEC-BLUR）")
        .text("at", "", "指摘の位置（sdh check の結果の位置。例：spec/features/FEAT-0012.yaml:6）")
        .text("reason", "", "受け容れる理由（必須）")
        .text("until", "", "見直しの期限（YYYY-MM-DD。この日までは受容済み。過ぎると警告に戻る）。付けなければ期限なし")
        .text("risk", "", "容認するリスクの内容（sdh status に出る文）")
        .text("level", "", "容認する指摘のレベル（このレベルまで）")
        .switch("list", "容認したリスクの一覧を出す")
        .switch("remove", "容認したリスクを取り下げる");
    let Some(given) = options.parse(&rest, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let (is_list, is_remove) = (given.is_on("list"), given.is_on("remove"));
    if is_list || is_remove || !given.text("risk").is_empty() || !given.text("level").is_empty() {
        let is_mixed = !given.text("law").is_empty() || (is_list && is_remove) || !given.positional().is_empty();
        if is_mixed {
            return Err(console.unusable(USAGE));
        }
        return if is_list {
            list_risks(&given, console)
        } else if is_remove {
            remove_risk(&given, yes, console)
        } else {
            accept_risk(&given, yes, console)
        };
    }
    if yes {
        return Err(console.unusable(USAGE));
    }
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

/// 仕様を読み、容認したリスクの記録と一緒に返す。記録を読めなければ、何も変えずに終わる。
fn open_risks(given: &ParsedArgs, console: &mut Console, then: &mut dyn FnMut(&ConfirmedProject, RiskRecords, &mut Console) -> Outcome) -> Outcome {
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let records = project.records.risks().map_err(|reason| console.unusable(reason))?;
    then(&project, records, console)
}

fn accept_risk(given: &ParsedArgs, yes: bool, console: &mut Console) -> Outcome {
    let (content, at, reason) = (given.text("risk").trim(), given.text("at"), given.text("reason").trim());
    let (level, until) = (given.text("level"), given.text("until"));
    if content.is_empty() || at.is_empty() || reason.is_empty() || level.is_empty() {
        return Err(console.unusable(USAGE));
    }
    let Some(level) = FindingLevel::parse(level) else {
        return Err(console.unusable(format_args!("--level は {LEVEL_NAMES} のどれかです: {level}")));
    };
    check_deadline(until, console)?;
    console.require_human()?;
    open_risks(given, console, &mut |project, mut records, console| {
        let root = given.text("root");
        let by = console.who(root, "容認する人")?;
        let risk = AcceptedRisk {
            content: content.into(),
            level: level.name().into(),
            position: at.into(),
            reason: reason.into(),
            by,
            at: now_rfc3339(),
            until: until.into(),
        };
        console.say(risk_line(&risk, &today()));
        if !yes {
            console.ask_or_stop("このリスクを容認します。よいですか？", "やめました")?;
        }
        records.replace(vec![risk]);
        let path = project.records.save_risks(&records).map_err(|reason| console.unusable(reason))?;
        console.say(format_args!("記録しました：{path}（この記録をコミットしてください）"));
        Ok(())
    })
}

fn list_risks(given: &ParsedArgs, console: &mut Console) -> Outcome {
    open_risks(given, console, &mut |_, records, console| {
        if records.risks.is_empty() {
            console.say("容認したリスクはありません");
            return Ok(());
        }
        console.say(format_args!("容認したリスク：{} 件", records.risks.len()));
        let today = today();
        records.risks.iter().for_each(|risk| console.say(risk_line(risk, &today)));
        Ok(())
    })
}

fn remove_risk(given: &ParsedArgs, yes: bool, console: &mut Console) -> Outcome {
    let (content, at) = (given.text("risk").trim(), given.text("at"));
    if content.is_empty() || at.is_empty() {
        return Err(console.unusable(USAGE));
    }
    console.require_human()?;
    open_risks(given, console, &mut |project, mut records, console| {
        let Some(risk) = records.find(content, at) else {
            return Err(console.refuse(Refusal::not_allowed("内容と位置の合う、容認したリスクはありません（sdh accept --list で確認してください）")));
        };
        console.say(risk_line(risk, &today()));
        if !yes {
            console.ask_or_stop("この容認を取り下げます。よいですか？", "やめました")?;
        }
        records.remove(content, at);
        let path = project.records.save_risks(&records).map_err(|reason| console.unusable(reason))?;
        console.say(format_args!("取り下げました：{path}（この記録をコミットしてください）"));
        Ok(())
    })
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
