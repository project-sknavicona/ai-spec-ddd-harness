//! コマンドの引数の振り分けと、コンテキストどうしの接続だけを行う（ADR-0001-ONE-WAY）。
//! 1 つのプロセスとして動かすのは [`start`]、入出力と人の端末かの確認を差し替えて動かすのは [`run`]。

mod usage;

use std::io::Write;

use crate::attestation::application::old_links::OldLinks;
use crate::attestation::presentation::{attest, env_attest, recheck};
use crate::confirmation::application::one_collector::OneCollector;
use crate::confirmation::infrastructure::human_terminal::check_human;
use crate::confirmation::presentation::console::Console;
use crate::confirmation::presentation::{accept, check, ci, complete, delegate, env_list, impact, merge_records, panel, resolve, restart, review, sign, undo, why};
use crate::gate::presentation::{contract, hook, status};
use crate::observation::presentation::{observe, visual};
use crate::showcase::application::judged_inputs::JudgedInputs;
use crate::showcase::application::viewed_project::ExplainInputs;
use crate::showcase::infrastructure::voice_environment;
use crate::showcase::presentation::{demo, explain_command, wording};
use crate::specification::presentation::{external, init, migrate, new, story};
use crate::verdict::domain::confirmed::SignoffKind;
use usage::USAGE;

/// 実行している sdh のバージョン。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const EXIT_OK: i32 = 0;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;

/// プロセスの引数と標準入出力でコマンドを実行し、終了コードを返す。
pub fn start() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut stdin, mut stdout, mut stderr) = (std::io::stdin().lock(), std::io::stdout().lock(), std::io::stderr().lock());
    let code = run(&args, &mut Console { stdin: &mut stdin, stdout: &mut stdout, stderr: &mut stderr, check_human: &check_human });
    let _ = stdout.flush();
    code
}

/// コマンドを実行し、終了コードを返す。args の先頭はサブコマンドの名前。
pub fn run(args: &[String], console: &mut Console) -> i32 {
    let Some((command, args)) = args.split_first() else {
        let _ = write!(console.stderr, "{USAGE}");
        return EXIT_USAGE;
    };
    let collector = &OneCollector::new(VERSION);
    let (out, err) = (&mut *console.stdout, &mut *console.stderr);
    match command.as_str() {
        "init" => init::init(args, out, err),
        "new" => new::new_element(args, out, err),
        "story" => story::story(args, out, err),
        "external" => external::external(args, out, err),
        "migrate" => migrate::migrate(args, VERSION, out, err),
        "observe" => observe::observe(args, VERSION, out, err),
        "visual" => visual::visual(args, out, err),
        "attest" => attest::attest(args, VERSION, out, err),
        "env" => match args.split_first() {
            Some((command, args)) if command == "attest" => env_attest::attest(args, VERSION, out, err),
            Some((command, args)) if command == "list" => env_list::list(args, collector, console),
            _ => {
                let _ = writeln!(err, "{}\n{}", env_attest::USAGE, env_list::USAGE);
                EXIT_USAGE
            }
        },
        "recheck" => recheck::recheck(args, out, err),
        "check" => check::check(args, collector, console),
        "why" => why::why(args, collector, console),
        "impact" => impact::impact(args, collector, console),
        "examine" => sign::sign(SignoffKind::Examination, args, VERSION, collector, console),
        "approve" => sign::sign(SignoffKind::Approval, args, VERSION, collector, console),
        "accept" => accept::accept(args, collector, console),
        "restart" => restart::restart(args, console),
        "undo" => undo::undo(args, console),
        "delegate" => delegate::delegate(args, console),
        "complete" => complete::complete(args, console),
        "merge-records" => merge_records::merge_records(args, console),
        "panel" => panel::panel(args, VERSION, collector, console),
        "review" => review::review(args, VERSION, console),
        "resolve" => resolve::resolve(args, collector, console),
        "ci" => ci::ci(args, console),
        "demo" => demo::demo(args, &voice_environment::current(), out, err),
        "explain" => {
            let links = OldLinks::default();
            let inputs = || Box::new(JudgedInputs::new(collector.clone(), links.clone())) as Box<dyn ExplainInputs>;
            explain_command::explain(args, &voice_environment::current(), &inputs, out, err)
        }
        "wording" => wording::wording(args, out, err),
        "contract" => contract::contract(args, out, err),
        "hook" => hook::hook(args, collector, &mut console.stdin, out, err),
        "status" => status::status(args, out, err),
        "version" | "--version" => {
            let _ = writeln!(out, "sdh {VERSION}");
            EXIT_OK
        }
        "help" | "-h" | "--help" => {
            let _ = write!(out, "{USAGE}");
            EXIT_OK
        }
        other => {
            let _ = write!(err, "不明なコマンドです: {other}\n{USAGE}");
            EXIT_USAGE
        }
    }
}
