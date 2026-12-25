//! sdh impact：変更要求・仕様の要素・根拠の参照先から、影響範囲を求める。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::one_collector::OneCollector;
use crate::foundation::domain::args::CommandOptions;
use crate::verdict::domain::impact::origin::ImpactOrigin;
use crate::verdict::presentation::impact::{impact_json, impact_text};

pub fn impact(args: &[String], collector: &OneCollector, console: &mut Console) -> i32 {
    exit_code(run(args, collector, console))
}

fn run(args: &[String], collector: &OneCollector, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("impact").text("root", ".", ROOT_HELP).text("format", "text", "出力の形（text / json）");
    let options = options.text("basis", "", "根拠（basis）の参照先。この文字列を参照先に含む根拠を持つ要素を起点にする");
    let given = options.parse(args, console.stderr).ok_or(Stopped(EXIT_USAGE))?;
    let basis = given.text("basis");
    // 起点は、ID か根拠の参照先のどちらか 1 つ
    let origin = match (given.positional(), basis.trim().is_empty()) {
        ([], false) => ImpactOrigin::Basis(basis),
        ([element], true) => ImpactOrigin::Element(element),
        _ => return Err(console.unusable("使い方: sdh impact <CHG または ID>\n        sdh impact --basis <根拠の参照先>")),
    };
    let loaded = console.load(given.text("root"))?;
    let impact = collector.judged(&loaded, None).impact(origin).map_err(|reason| console.unusable(reason))?;
    // 知らない形式は断らず、文字で出す（0.9.19 と同じ）
    console.write(if given.text("format") == "json" { impact_json(&impact) } else { impact_text(&impact) });
    Ok(())
}
