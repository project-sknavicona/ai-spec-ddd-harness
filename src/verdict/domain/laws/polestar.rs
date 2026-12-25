//! POLESTAR-CLEAN：手本コードのファイルが、仕様とコードのずれを指摘されていないか。

use crate::specification::domain::spec::Spec;
use crate::verdict::domain::finding::{Finding, Gap};

/// ほかの法則の指摘から求める。元の指摘が警告でも、手本にしたコードではエラーにする。
pub fn check(spec: &Spec, others: &[Finding]) -> Vec<Finding> {
    let polestars = spec.polestars.iter().flat_map(|doc| &doc.value.polestars);
    let on = |path: &str, finding: &Finding| finding.gap == Gap::Inner && finding.trace.iter().any(|at| file_of(at) == path);
    let question = "このコードを手本として真似させてよいですか。手本コードを直しますか、それとも登録を解除しますか";
    polestars
        .flat_map(|polestar| others.iter().filter(|f| on(&polestar.path, f)).map(move |finding| (polestar, finding)))
        .map(|(polestar, finding)| {
            let message = format!("手本コード（{}）の {} が {} に違反しています：{}", polestar.pattern, polestar.path, finding.law, finding.message);
            Finding {
                gap: Gap::Inner,
                strength: finding.strength,
                facts: finding.facts.clone(),
                trace: finding.trace.clone(),
                ..Finding::error("POLESTAR-CLEAN", message, question)
            }
        })
        .collect()
}

/// 位置のファイル。最後の `:` から後を除く。
fn file_of(at: &str) -> &str {
    at.rsplit_once(':').map_or(at, |(file, _)| file)
}
