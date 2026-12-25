//! sdh why：値を集めて判定した結果を、根拠を表示する verdict のコマンドに渡す。

use super::console::{Console, NO_SPEC};
use crate::confirmation::application::one_collector::OneCollector;
use crate::specification::application::load::load;
use crate::verdict::presentation::why::{self, Judged};

pub fn why(args: &[String], collector: &OneCollector, console: &mut Console) -> i32 {
    let judge = |root: &std::path::Path| {
        let judged = collector.judged(&load(root).map_err(|_| NO_SPEC.to_string())?, None);
        Ok(Judged { report: judged.report, facts: judged.input.observed.facts })
    };
    why::why(args, &judge, console.stdout, console.stderr)
}
