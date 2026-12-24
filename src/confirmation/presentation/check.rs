//! sdh check：仕様とコードを検査し、結果を出す。

use std::path::Path;

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_USAGE, ROOT_HELP, TODAY_HELP};
use crate::confirmation::application::one_collector::OneCollector;
use crate::foundation::domain::args::CommandOptions;
use crate::verdict::presentation::{self as shown, report_json, report_sarif, report_text};

pub fn check(args: &[String], collector: &OneCollector, console: &mut Console) -> i32 {
    exit_code(run(args, collector, console))
}

fn run(args: &[String], collector: &OneCollector, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("check")
        .text("root", ".", ROOT_HELP)
        .text("format", "text", "出力の形（text / json / sarif）。sarif は SARIF 2.1.0（GitHub の code scanning などに載せる）")
        .text("base", "", "比較する基点（git のコミット・枝・タグ）")
        .switch("new-only", "基点から新たに生じた指摘だけを出す（基点の既定は HEAD）")
        .text("today", "", TODAY_HELP);
    let given = options.parse(args, console.stderr).ok_or(Stopped(EXIT_USAGE))?;
    let today = console.today(given.text("today"))?;
    let format = given.text("format");
    if !matches!(format, "text" | "json" | "sarif") {
        return Err(console.unusable(format_args!("--format は text・json・sarif のどれかです: {format}")));
    }
    let (root, new_only) = (given.text("root"), given.is_on("new-only"));
    let base = if new_only && given.text("base").is_empty() { "HEAD" } else { given.text("base") };
    // 基点を取り出せないことは、今の仕様が無いことより先に示す
    let base = match base {
        "" => None,
        base => Some(collector.judged_baseline(Path::new(root), base, today).map_err(|reason| console.unusable(reason))?),
    };
    let loaded = console.load(root)?;
    let report = match base {
        Some(base) => collector.compared(&loaded, today, base),
        None => collector.judged(&loaded, today).report,
    };
    let report = if new_only { report.new_only() } else { report };
    console.write(match format {
        "json" => report_json::json(&report),
        "sarif" => report_sarif::sarif(&report, loaded.spec.laws.as_ref().map(|laws| &laws.value), &collector.tool_version),
        _ => report_text::text(&report),
    });
    match shown::exit_code(report.verdict) {
        0 => Ok(()),
        code => Err(Stopped(code)),
    }
}
