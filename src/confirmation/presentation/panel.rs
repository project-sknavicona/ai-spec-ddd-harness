//! `sdh panel`：人に任されている間に、AI の合議の票を検査し、過半数が賛成なら審査・承認を記録する。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_FAIL, EXIT_USAGE, ROOT_HELP, TODAY_HELP};
use crate::confirmation::application::judging::Judging;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::readiness::RelatedFindings;
use crate::confirmation::domain::panel::{MAX_ROUNDS, PANEL_BY, PanelInput, Tally, Vote};
use crate::confirmation::domain::signoff::{SignedBy, kind_of_stage, sorted_by_path};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::yaml_decode::from_str;
use crate::foundation::infrastructure::clock::now_rfc3339;

const FROM_HELP: &str = "合議の票を書いた YAML のファイル（votes: 5 票、items: 残す要判断事項の理由）";
const USAGE: &str = "使い方: sdh panel --from <票のファイル> <工程成果物>（field・strategy・model・feature・verify・change:<ID>）";

/// tool_version は、記録に書く sdh のバージョン。
pub fn panel(args: &[String], tool_version: &str, judging: &dyn Judging, console: &mut Console) -> i32 {
    exit_code(run(args, tool_version, judging, console))
}

fn run(args: &[String], tool_version: &str, judging: &dyn Judging, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("panel").text("root", ".", ROOT_HELP).text("from", "", FROM_HELP).text("today", "", TODAY_HELP);
    let Some(given) = options.parse(args, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let today = console.today(given.text("today"))?;
    let from = given.text("from");
    let bundle = match given.positional() {
        [bundle] if !from.is_empty() => console.bundle(bundle)?,
        _ => return Err(console.unusable(USAGE)),
    };
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let turn = project.start_panel(&bundle).map_err(|refusal| console.refuse(refusal))?;
    let report = judging.report(&loaded, today);
    project.check_change_receipt(&bundle, judging, &report).map_err(|refusal| console.refuse(refusal))?;
    let findings = RelatedFindings::of(&report, &bundle, &project.files_of(&bundle));
    findings.refuse_errors(&bundle, "合議にかけてください").map_err(|refusal| console.refuse(refusal))?;

    let input = read_votes(from).map_err(|reason| console.unusable(format_args!("{from} を読めません: {reason}")))?;
    let tally = Tally::of(&input.votes).map_err(|problem| console.unusable(format_args!("{from}：{problem}")))?;
    let signed = SignedBy { by: PANEL_BY.into(), at: now_rfc3339(), tool_version: tool_version.to_string() };
    let answers = if tally.is_passed() {
        // 要判断事項を求められなければ、無いものとして進む
        let points = judging.decision_points(&loaded, &bundle).unwrap_or_default();
        project.panel_answers(&bundle, &points, &input, &signed.at).map_err(|refusal| console.refuse(refusal))?
    } else {
        vec![]
    };
    // 合議の記録を書き換える前に求める。前の合議の記録から、期限の始まりを補うことがあるため
    let started = project.deadline_start_by_panel(&bundle, tally.is_passed(), &signed.at).map_err(|refusal| console.refuse(refusal))?;
    let files = sorted_by_path(project.snapshot(&bundle).map_err(|reason| console.unusable(reason))?);
    let rejections: String = input.votes.iter().filter(|vote| vote.is_reject()).map(rejection_text).collect();
    let mut saved = vec![project.save_votes(&turn, tally, input, &signed, files.clone()).map_err(|reason| console.unusable(reason))?];
    if let Some(delegations) = started {
        saved.push(project.records.save_delegations(&delegations).map_err(|reason| console.unusable(reason))?);
    }
    let counts = format!("賛成 {} 票・反対 {} 票", tally.approvals, tally.rejections());
    if !tally.is_passed() {
        console.say(format_args!("{bundle} は、AI の合議で通りませんでした（{counts}。{} 回目）", turn.round));
        console.write(rejections);
        console.say(format_args!("反対の理由を直してから、もう一度合議にかけてください（{MAX_ROUNDS} 回まで）。記録：{}", saved.join("・")));
        return Err(Stopped(EXIT_FAIL));
    }
    saved.extend(project.save_panel_signoff(&bundle, &signed, files, answers).map_err(|reason| console.unusable(reason))?);
    console.say(format_args!(
        "{bundle} は、AI の合議で通りました（{counts}）。{}として記録しました：{}（この記録をコミットしてください）",
        kind_of_stage(bundle.stage()).text(),
        saved.join("・")
    ));
    Ok(())
}

fn read_votes(from: &str) -> Result<PanelInput, String> {
    let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
    from_str(&text).map_err(|e| e.to_string())
}

/// 反対の票の、理由と気になったこと。
fn rejection_text(vote: &Vote) -> String {
    let concerns: String = vote.concerns.iter().map(|concern| format!("    - {concern}\n")).collect();
    format!("  [反対] {}（{}）：{}\n{concerns}", vote.panelist, vote.stance, vote.reason)
}
