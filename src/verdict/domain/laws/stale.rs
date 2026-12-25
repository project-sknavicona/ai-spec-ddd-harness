//! 古くなったものを見る法則：SIGNOFF-STALE・VISUAL-STALE。

use std::collections::BTreeMap;

use crate::observation::domain::unobserved::Unobserved;
use crate::observation::domain::visual_entry::VisualStatus;
use crate::verdict::domain::confirmed::SignoffStatus;
use crate::verdict::domain::finding::{Finding, Gap};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// SIGNOFF-STALE：記録のある審査・承認が失効していないか。先の工程に進めるかは、フックと skill が状態を見て決める。
pub fn signoff(input: &JudgeInput) -> LawOutcome {
    let mut findings = vec![];
    for state in input.signoffs.iter().filter(|s| s.status == SignoffStatus::Stale) {
        let Some(record) = &state.record else { continue };
        let message = format!("工程成果物 {} の{}が失効しています（{}）", state.bundle, state.kind.text(), state.reason);
        let question = format!("変わった内容を確認し直しますか（sdh {} {}）", state.kind.command(), state.bundle);
        findings.push(Finding { degree: state.changed.len() as f64, ..Finding::warning("SIGNOFF-STALE", message, question).at([record]) });
    }
    LawOutcome { findings, ..Default::default() }
}

/// VISUAL-STALE：目視の形と出典が正しいか。古い目視は、判定に使わず、出典のファイルごとに未観測として出す。
pub fn visual(input: &JudgeInput) -> LawOutcome {
    let mut out = LawOutcome::default();
    let mut stale: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in &input.observed.visual {
        match entry.status() {
            VisualStatus::Fresh => {}
            VisualStatus::Stale => *stale.entry(entry.source()).or_default() += 1,
            VisualStatus::Invalid => {
                let message = format!("目視の形か出典が違います：{}", entry.reason());
                let question = "この目視を書き直しますか。出典のファイルが消えたなら、目視も削除しますか";
                let finding = Finding::error("VISUAL-STALE", message, question).at([format!("{}:{}", entry.file(), entry.line())]);
                out.findings.push(Finding { gap: Gap::Visual, ..finding });
            }
        }
    }
    let reason = "目視が古い（目視の後に出典のファイルが変わった）。sdh visual plan で、目視をやり直す部分が分かる";
    out.unobserved = stale.into_iter().map(|(source, n)| Unobserved::new(format!("{source} の目視（{n} 件）"), reason)).collect();
    out
}
