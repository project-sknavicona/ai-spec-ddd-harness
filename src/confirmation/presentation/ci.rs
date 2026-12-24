//! sdh ci signoffs：CI で、範囲の中で追加・変更した審査・承認の記録を検査する。

use std::path::Path;

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_FAIL, EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::ci_records::CiRecords;
use crate::confirmation::application::project::ConfirmedProject;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::git::prefix;
use crate::foundation::domain::github::annotation;
use crate::foundation::infrastructure::{git, github};

pub fn ci(args: &[String], console: &mut Console) -> i32 {
    exit_code(run(args, console))
}

fn run(args: &[String], console: &mut Console) -> Outcome {
    let Some(("signoffs", args)) = args.split_first().map(|(name, rest)| (name.as_str(), rest)) else {
        return Err(console.unusable("使い方: sdh ci signoffs [--root <パス>] [--base <基点>] [--head <先端>]"));
    };
    let options = CommandOptions::new("ci signoffs")
        .text("root", ".", ROOT_HELP)
        .text("base", "", "確認する範囲の基点（省略すると、GitHub Actions ではイベントから取る。それ以外では全履歴）")
        .text("head", "HEAD", "確認する範囲の先端");
    let given = options.parse(args, console.stderr).ok_or(Stopped(EXIT_USAGE))?;
    let in_actions = github::running_in_actions();
    let run_git = git::runner(Path::new(given.text("root")));
    let (mut base, mut head) = (given.text("base").to_string(), given.text("head").to_string());
    if base.is_empty() && in_actions {
        let range = github::event_range().map_err(|reason| console.unusable(reason))?;
        base = range.usable_base(&run_git);
        head = if range.head.is_empty() { head } else { range.head };
    }
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let problems = CiRecords { project: &project, git: &run_git, base: &base, head: &head }.problems();
    if problems.is_empty() {
        console.say("審査・承認の記録に問題はありません");
        return Ok(());
    }
    // 注記のパスは、リポジトリの最上位から
    let prefix = if in_actions { prefix(&run_git) } else { String::new() };
    for problem in &problems {
        match (in_actions, problem.file.as_str()) {
            (true, "") => console.say(annotation("error", "", 0, &problem.message)),
            (true, file) => console.say(annotation("error", &format!("{prefix}{file}"), 0, &problem.message)),
            (false, file) => console.say(format_args!("[エラー] {file}  {}", problem.message)),
        }
    }
    Err(Stopped(EXIT_FAIL))
}
