//! `sdh review`：AI レビューの結果を記録し、確認の前に直すことを示す。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_FAIL, EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::domain::review::{ReviewInput, required_reviewers};
use crate::confirmation::domain::solo::Method;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::yaml_decode::from_str;
use crate::foundation::infrastructure::clock::now_rfc3339;

const FROM_HELP: &str = "AI レビュアーの結果を書いた YAML のファイル（reviews: レビュアーごとの、直さずに残した指摘）";
const USAGE: &str = "使い方: sdh review [--from <結果のファイル>] <工程成果物>（model・feature:<ID>・verify:<ID>・change:<ID>）";

/// tool_version は、記録に書く sdh のバージョン。
pub fn review(args: &[String], tool_version: &str, console: &mut Console) -> i32 {
    exit_code(run(args, tool_version, console))
}

fn run(args: &[String], tool_version: &str, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("review").text("root", ".", ROOT_HELP).text("from", "", FROM_HELP);
    let Some(given) = options.parse(args, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let [bundle] = given.positional() else { return Err(console.unusable(USAGE)) };
    let bundle = console.bundle(bundle)?;
    if required_reviewers(bundle.stage()).is_empty() {
        let text = format!("工程成果物 {bundle} には、AI レビューの記録は要りません（記録するのは model・feature・verify・change）");
        return Err(console.unusable(text));
    }
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let from = given.text("from");
    if !from.is_empty() {
        let source = std::fs::read_to_string(from).map_err(|e| console.unusable(format_args!("{from} を読めません: {e}")))?;
        let input: ReviewInput = from_str(&source).map_err(|e| console.unusable(format_args!("{from} を読めません: {e}")))?;
        let recorded = project.record_review(&bundle, input, tool_version, &now_rfc3339());
        let (path, review) = recorded.map_err(|reason| console.unusable(reason))?;
        console.say(format_args!("記録しました：{path}（{} 回目。この記録をコミットしてください）", review.round));
    }
    let problems = project.review_problems(&bundle);
    problems.iter().for_each(|problem| console.say(format_args!("[未了] {problem}")));
    if let Method::ApprovalNeeded(reasons) = project.method(&bundle) {
        console.say(format_args!("{bundle} は、一人では通せません（書いた人以外の承認が要る）："));
        reasons.iter().for_each(|reason| console.say(format_args!("  - {reason}")));
    }
    if !problems.is_empty() {
        return Err(Stopped(EXIT_FAIL));
    }
    console.say(format_args!("{bundle} の AI レビューの記録に問題はありません"));
    Ok(())
}
