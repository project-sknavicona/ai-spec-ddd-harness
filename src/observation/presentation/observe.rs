//! sdh observe：観測事実を、1 行に 1 件の JSON で出す。

use std::io::Write;

use super::{EXIT_OK, EXIT_USAGE, ROOT_HELP, load_or_report};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::json::{ToJson, compact_escaped};
use crate::observation::application;
use crate::observation::domain::fact::Fact;

/// tool_version は、実行している sdh のバージョン。
pub fn observe(args: &[String], tool_version: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("observe").text("root", ".", ROOT_HELP).text("origin", "", "出どころで絞る（spec / telescope / visual）");
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    let facts = application::observe::observe(&loaded, tool_version).facts;
    let problems = loaded.all_problems(tool_version).len();
    if problems > 0 {
        let _ = writeln!(stderr, "仕様の形の問題が {problems} 件あります（sdh check で見られます）。読めた範囲の観測事実を出します");
    }
    let origin = given.text("origin");
    for fact in facts.iter().filter(|f| origin.is_empty() || f.origin().name() == origin) {
        let _ = writeln!(stdout, "{}", line(fact));
    }
    EXIT_OK
}

/// 観測事実の 1 行。`<`・`>`・`&` は、そのままの文字で出す。
/// 値にもともと `\u003c` という 6 文字があると、それも置き換わり、JSON として読めなくなる（0.9.19 と同じ出力にするため。FEAT-0024-COMPAT の詳細の表）。
fn line(fact: &Fact) -> String {
    compact_escaped(&fact.to_json()).replace("\\u003c", "<").replace("\\u003e", ">").replace("\\u0026", "&")
}
